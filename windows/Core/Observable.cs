using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace Messagerie;

/// <summary>Ce que les écrans regardent changer.</summary>
public abstract class Observable : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    protected void Set<T>(ref T field, T value, [CallerMemberName] string name = "")
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return;
        field = value;
        Changed(name);
    }

    protected void Changed(string name) => PropertyChanged?.Invoke(this, new(name));
}
