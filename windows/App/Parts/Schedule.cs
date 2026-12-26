using Messagerie.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Choisir quand un message partira.</summary>
internal sealed class Schedule
{
    private readonly (string Name, long At)[] near = [.. Moments.Near(DateTime.Now).Select(one => (one.Name, Moments.Seconds(one.At)))];
    private readonly List<Toggled> proposed = [];
    private readonly Field text = new() { Label = Words.ScheduleMessage, Tall = true };
    private readonly CalendarDatePicker day;
    private readonly TimePicker hour;
    private readonly Question question;
    private readonly Button submit;
    private long at;

    /// <summary>L'app remplit elle-même les champs : ce n'est pas un choix.</summary>
    private bool filling;

    /// <param name="message">Déjà programmé : son texte peut changer aussi.</param>
    /// <param name="confirm">Rend le code de l'erreur, s'il y en a une.</param>
    public static Task Ask(UIElement from, Message? message, Func<long, string, Task<string?>> confirm) =>
        new Schedule(from, message, confirm).Show();

    private Schedule(UIElement from, Message? message, Func<long, string, Task<string?>> confirm)
    {
        var now = DateTime.Now;
        day = new()
        {
            Header = Title(Words.ScheduleDay),
            Language = "fr-FR",
            DateFormat = "{dayofweek.full} {day.integer} {month.full}",
            FirstDayOfWeek = Windows.Globalization.DayOfWeek.Monday,
            MinDate = now.Date,
            MaxDate = Moments.LastDay(now),
            HorizontalAlignment = HorizontalAlignment.Stretch,
        };
        hour = new()
        {
            Header = Title(Words.ScheduleTime),
            Language = "fr-FR",
            ClockIdentifier = "24HourClock",
            BorderBrush = App.Of<Brush>("Line"),
            HorizontalAlignment = HorizontalAlignment.Stretch,
        };
        AutomationProperties.SetName(day, Words.ScheduleDay);
        AutomationProperties.SetName(hour, Words.ScheduleTime);
        var offers = new Wrap { Gap = 8, LineGap = 8 };
        foreach (var (name, moment) in near)
        {
            var one = new Toggled { Content = name, Style = App.Of<Style>("SmallChoice") };
            one.Asked += () => Choose(moment);
            proposed.Add(one);
            offers.Children.Add(one);
        }
        text.Text = message?.Text ?? "";
        text.Visibility = See.If(message != null);
        question = new(from, Words.Schedule, new StackPanel { Spacing = 16, Children = { text, offers, day, hour } });
        submit = question.Add("", "PrimaryButton", async () =>
            Moments.Refusal(at, Dates.Now) ?? (await confirm(at, text.Text.ReplaceLineEndings("\n")) is { } error ? Words.Error(error) : null));
        question.Leaves(Words.Cancel, "PlainButton");
        day.DateChanged += (_, _) => Pick();
        hour.SelectedTimeChanged += (_, _) => Pick();
        Choose(message?.At is { } before && before > Dates.Now ? before : near[0].At);
    }

    private static TextBlock Title(string name) => new() { Text = name, Style = App.Of<Style>("Strong"), Foreground = App.Of<Brush>("Ink") };

    private Task Show() => question.Show(() =>
    {
        if (text.Visibility == Visibility.Visible) text.Enter();
        else proposed[0].Focus(FocusState.Programmatic);
    });

    private void Pick()
    {
        if (filling) return;
        // Sans jour ni heure, on garde ce qui était choisi.
        var before = Moments.Here(at);
        Choose(Moments.Seconds((day.Date?.Date ?? before.Date) + (hour.SelectedTime ?? before.TimeOfDay)));
    }

    private void Choose(long moment)
    {
        at = moment;
        question.Trouble = null;
        var here = Moments.Here(at);
        filling = true;
        (day.Date, hour.SelectedTime) = (here.Date, here.TimeOfDay);
        filling = false;
        for (var i = 0; i < near.Length; i++)
        {
            var chosen = near[i].At == at;
            proposed[i].IsChecked = chosen;
            proposed[i].Background = App.Of<Brush>(chosen ? "Action" : "Clear");
            proposed[i].Foreground = App.Of<Brush>(chosen ? "OnAction" : "Action");
        }
        submit.Content = Words.ScheduleFor(Dates.Moment(at, Dates.Now));
    }
}
