using System.Diagnostics;
using System.Runtime.InteropServices;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Definitions;
using FlaUI.UIA3;

namespace Messagerie.Screens;

/// <summary>
/// Débranche les micros, ou les haut-parleurs, comme le fait le panneau « Son » de Windows. Les
/// remet à la fin, même ceux qu'un essai interrompu avait oubliés.
/// </summary>
internal sealed class Unplugged : IDisposable
{
    private readonly IPolicyConfig policy = (IPolicyConfig)new PolicyConfig();
    private readonly string[] all;
    private const int Active = 1;
    private const int Off = 2;

    private Unplugged(int flow)
    {
        var devices = (IMMDeviceEnumerator)new MMDeviceEnumerator();
        Marshal.ThrowExceptionForHR(devices.EnumAudioEndpoints(flow, Active | Off, out var found));
        found.GetCount(out var count);
        all = [.. Enumerable.Range(0, (int)count).Select(one =>
        {
            found.Item((uint)one, out var device);
            device.GetId(out var id);
            return id;
        })];
        Assert.NotEmpty(all);
        Show(false);
    }

    public static Unplugged Microphones() => new(1);

    public static Unplugged Speakers() => new(0);

    private void Show(bool shown)
    {
        foreach (var one in all) Marshal.ThrowExceptionForHR(policy.SetEndpointVisibility(one, (short)(shown ? 1 : 0)));
        // Windows en choisit un autre, ou plus aucun.
        Thread.Sleep(500);
    }

    public void Dispose() => Show(true);

    /// <summary>Ce qui sort des haut-parleurs en ce moment, de 0 à 1.</summary>
    public static float Loudness()
    {
        ((IMMDeviceEnumerator)new MMDeviceEnumerator()).GetDefaultAudioEndpoint(0, 0, out var device);
        device.Activate(typeof(IAudioMeterInformation).GUID, 1, 0, out var meter);
        ((IAudioMeterInformation)meter).GetPeakValue(out var peak);
        return peak;
    }

    [ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioMeterInformation
    {
        void GetPeakValue(out float peak);
    }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    private class MMDeviceEnumerator;

    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceEnumerator
    {
        [PreserveSig]
        int EnumAudioEndpoints(int flow, int states, out IMMDeviceCollection found);

        void GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device);
    }

    [ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceCollection
    {
        void GetCount(out uint count);

        void Item(uint at, out IMMDevice device);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDevice
    {
        void Activate(in Guid what, int context, nint options, [MarshalAs(UnmanagedType.IUnknown)] out object made);

        void Unused();

        void GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
    }

    [ComImport, Guid("870AF99C-171D-4F9E-AF0D-E63DF40C2BC9")]
    private class PolicyConfig;

    [ComImport, Guid("F8679F50-850A-41CF-9C72-430F290290C8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPolicyConfig
    {
        void Unused1();

        void Unused2();

        void Unused3();

        void Unused4();

        void Unused5();

        void Unused6();

        void Unused7();

        void Unused8();

        void Unused9();

        void Unused10();

        void Unused11();

        [PreserveSig]
        int SetEndpointVisibility([MarshalAs(UnmanagedType.LPWStr)] string id, short visible);
    }
}

/// <summary>« Autoriser les applications de bureau à accéder à votre micro », éteint dans les vrais Paramètres. Rallumé à la fin.</summary>
internal sealed class Forbidden : IDisposable
{
    private const string Switch = "SystemSettings_CapabilityAccess_Microphone_ClassicGlobal_ToggleSwitch";

    public Forbidden() => Turn(ToggleState.Off);

    public void Dispose() => Turn(ToggleState.On);

    private static void Turn(ToggleState wanted) => Act(found =>
    {
        var toggle = found.Patterns.Toggle.Pattern;
        for (var tries = 0; tries < 20 && toggle.ToggleState.Value != wanted; tries++)
        {
            toggle.Toggle();
            Thread.Sleep(500);
        }
        Assert.Equal(wanted, toggle.ToggleState.Value);
    });

    /// <summary>Ce que fait cet essai sur l'interrupteur, une fois sa page ouverte.</summary>
    private static void Act(Action<AutomationElement> work)
    {
        using var automation = new UIA3Automation();
        using (Process.Start(new ProcessStartInfo("ms-settings:privacy-microphone") { UseShellExecute = true }))
        {
        }
        for (var tries = 0; tries < 60; tries++, Thread.Sleep(500))
        {
            if (Found(automation) is not { } found) continue;
            work(found);
            return;
        }
        Assert.Fail("la page du micro ne s'ouvre pas dans les Paramètres");
    }

    private static AutomationElement? Found(UIA3Automation automation)
    {
        try
        {
            return automation.GetDesktop().FindFirstDescendant(one => one.ByAutomationId(Switch));
        }
        // La page se dessine encore.
        catch (Exception change) when (change is COMException or FlaUI.Core.Exceptions.FlaUIException or TimeoutException)
        {
            return null;
        }
    }

    /// <summary>Cette page des Paramètres est ouverte.</summary>
    public static bool IsShown()
    {
        using var automation = new UIA3Automation();
        return Found(automation) != null;
    }
}
