//! La ligne qui relance l'app.

use std::path::Path;

use gtk::glib;
use messagerie_linux::place::command;

/// Lue comme le fait un bureau, elle redonne le bon programme.
#[test]
fn any_folder_can_be_launched() {
    for folder in ["/home/léa", "/home/Mes apps", "/a$b", "/a`b", "/a\"b", "/a\\b", "/50%u", "/a'b"]
    {
        let program = format!("{folder}/messagerie");
        let line = command(Path::new(&program), Some("--discret")).unwrap();
        let file = glib::KeyFile::new();
        let entry = format!("[Desktop Entry]\nExec={line}\n");
        file.load_from_data(&entry, glib::KeyFileFlags::NONE).unwrap();
        let read = file.string("Desktop Entry", "Exec").unwrap().replace("%%", "%");
        let parts = glib::shell_parse_argv(read).unwrap();
        assert_eq!(parts, [program.as_str(), "--discret"], "{line}");
    }
    assert!(command(Path::new("/a\nExec=autre"), None).is_err());
}
