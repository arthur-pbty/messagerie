"""Ce qu'un vrai bureau fait à côté des fenêtres : les notifications, et les icônes de la barre.

`essai.Bureau` dit à l'essai ce qui est montré, et y touche à la place de la personne."""

import json
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

NOTICES = """<node><interface name="org.freedesktop.Notifications">
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/>
<arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/>
<arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/>
<arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/>
<arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
</interface></node>"""
ICONS = """<node><interface name="org.kde.StatusNotifierWatcher">
<method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
</interface></node>"""
TEST = """<node><interface name="essai.Bureau">
<method name="Do"><arg type="s" direction="in"/><arg type="s" direction="in"/>
<arg type="s" direction="out"/></method>
</interface></node>"""

# Partie de l'écran, elle est encore dans la liste du bureau.
listed = {}
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
shown, icons, sounds, count = {}, {}, 0, 0


def tell(signal, kinds, *what):
    bus.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications",
                    signal, GLib.Variant(kinds, what))


def notices(method, given):
    global count, sounds
    if method == "GetCapabilities":
        return GLib.Variant("(as)", (["actions", "body"],))
    if method == "GetServerInformation":
        return GLib.Variant("(ssss)", ("essai", "essai", "1", "1.2"))
    if method == "CloseNotification":
        if shown.pop(given[0], None) or listed.pop(given[0], None):
            tell("NotificationClosed", "(uu)", given[0], 3)
        return None
    _, old, _, title, body, actions, hints, _ = given
    if old not in shown:
        count += 1
        old = count
    sounds += not hints.get("suppress-sound", False)
    shown[old] = {"title": title, "body": body, "actions": actions}
    return GLib.Variant("(u)", (old,))


def ask(name, path, interface, method, given):
    return bus.call_sync(name, path, interface, method, given, None, 0, 5000, None).unpack()


def register(name):
    icons[name] = Gio.bus_watch_name_on_connection(
        bus, name, Gio.BusNameWatcherFlags.NONE, None, lambda *_: icons.pop(name, None))


def about(name):
    return ask(name, "/StatusNotifierItem", "org.freedesktop.DBus.Properties", "GetAll",
               GLib.Variant("(s)", ("org.kde.StatusNotifierItem",)))[0]


def test(what, which):
    if what == "shown":
        return [[one["title"], one["body"]] for one in shown.values()]
    if what == "sounds":
        return sounds
    if what in ("touch", "dismiss"):
        number = next(at for at, one in shown.items() if one["title"] == which)
        if what == "touch":
            assert shown[number]["actions"][0] == "default"
            tell("ActivationToken", "(us)", number, "jeton")
            tell("ActionInvoked", "(us)", number, "default")
        del shown[number]
        tell("NotificationClosed", "(uu)", number, 2)
        return None
    if what == "listed":
        return len(listed)
    if what == "expire":
        number = next(at for at, one in shown.items() if one["title"] == which)
        listed[number] = shown.pop(number)
        tell("NotificationClosed", "(uu)", number, 1)
        return None
    if what == "late":
        # Certains bureaux la retirent avant de dire qu'elle est touchée.
        number = next(at for at, one in shown.items() if one["title"] == which)
        del shown[number]
        tell("NotificationClosed", "(uu)", number, 2)
        tell("ActionInvoked", "(us)", number, "default")
        return None
    if what == "icons":
        return len(icons)
    name = next(iter(icons))
    if what == "icon":
        told = about(name)
        width, height, points = told["IconPixmap"][0]
        assert len(points) == width * height * 4 and any(points)
        return told["Title"]
    if what == "open":
        ask(name, "/StatusNotifierItem", "org.kde.StatusNotifierItem", "Activate",
            GLib.Variant("(ii)", (0, 0)))
        return None
    menu, kind = about(name)["Menu"], "com.canonical.dbusmenu"
    _, (_, _, lines) = ask(name, menu, kind, "GetLayout", GLib.Variant("(iias)", (0, -1, [])))
    if what == "menu":
        return [line[1]["label"] for line in lines]
    assert what == "choose"
    number = next(line[0] for line in lines if line[1]["label"] == which)
    ask(name, menu, kind, "Event",
        GLib.Variant("(isvu)", (number, "clicked", GLib.Variant("i", 0), 0)))
    return None


def called(_bus, _sender, _path, interface, method, given, call):
    try:
        if interface == "org.freedesktop.Notifications":
            call.return_value(notices(method, given.unpack()))
        elif interface == "org.kde.StatusNotifierWatcher":
            register(given.unpack()[0])
            call.return_value(None)
        else:
            call.return_value(GLib.Variant("(s)", (json.dumps(test(*given.unpack())),)))
    except Exception as error:  # noqa: BLE001 : tout se dit à l'essai
        call.return_dbus_error("essai.Erreur", f"{type(error).__name__}: {error}")


def read(*_):
    return GLib.Variant("b", True)


for name, path, xml in [
    ("org.freedesktop.Notifications", "/org/freedesktop/Notifications", NOTICES),
    ("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", ICONS),
    ("essai.Bureau", "/", TEST),
]:
    if name.split(".")[-1] in sys.argv[1:]:
        continue
    bus.register_object(path, Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0], called, read, None)
    Gio.bus_own_name_on_connection(bus, name, Gio.BusNameOwnerFlags.NONE, None, None)
GLib.MainLoop().run()
