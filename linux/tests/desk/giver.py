"""Une fenêtre d'où tirer un fichier, comme le gestionnaire de fichiers."""

import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

app = Gtk.Application()


def start(app):
    window = Gtk.ApplicationWindow(application=app)
    label = Gtk.Label(label="À tirer", hexpand=True, vexpand=True)
    source = Gtk.DragSource(actions=Gdk.DragAction.COPY)
    uri = Gio.File.new_for_path(sys.argv[1]).get_uri() + "\r\n"
    given = Gdk.ContentProvider.new_for_bytes("text/uri-list", GLib.Bytes.new(uri.encode()))
    source.set_content(given)
    label.add_controller(source)
    window.set_child(label)
    window.present()


app.connect("activate", start)
app.run()
