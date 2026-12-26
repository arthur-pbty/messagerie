//! L'icône à côté de l'heure, pour les bureaux qui en ont la place : un clic ouvre l'app, son
//! menu la quitte.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gtk::{
    gio::{self, DBusConnection, DBusNodeInfo},
    glib::{self, Variant, prelude::*},
};

use crate::words;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
const OPEN: i32 = 1;
const QUIT: i32 = 2;
/// L'enveloppe, de 64 points de côté.
const ICON: &[u8] = include_bytes!("../../data/tray.png");

const ITEM_KIND: &str = r#"<node><interface name="org.kde.StatusNotifierItem">
<property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/>
<property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
<property name="WindowId" type="i" access="read"/>
<property name="IconName" type="s" access="read"/>
<property name="IconPixmap" type="a(iiay)" access="read"/>
<property name="OverlayIconName" type="s" access="read"/>
<property name="AttentionIconName" type="s" access="read"/>
<property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
<property name="ItemIsMenu" type="b" access="read"/><property name="Menu" type="o" access="read"/>
<method name="ProvideXdgActivationToken"><arg type="s" direction="in"/></method>
<method name="ContextMenu"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="SecondaryActivate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="Scroll"><arg type="i" direction="in"/><arg type="s" direction="in"/></method>
</interface></node>"#;

const MENU_KIND: &str = r#"<node><interface name="com.canonical.dbusmenu">
<property name="Version" type="u" access="read"/>
<property name="TextDirection" type="s" access="read"/>
<property name="Status" type="s" access="read"/>
<property name="IconThemePath" type="as" access="read"/>
<method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/>
<arg type="as" direction="in"/><arg type="u" direction="out"/>
<arg type="(ia{sv}av)" direction="out"/></method>
<method name="GetGroupProperties"><arg type="ai" direction="in"/><arg type="as" direction="in"/>
<arg type="a(ia{sv})" direction="out"/></method>
<method name="GetProperty"><arg type="i" direction="in"/><arg type="s" direction="in"/>
<arg type="v" direction="out"/></method>
<method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/>
<arg type="v" direction="in"/><arg type="u" direction="in"/></method>
<method name="EventGroup"><arg type="a(isvu)" direction="in"/>
<arg type="ai" direction="out"/></method>
<method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method>
<method name="AboutToShowGroup"><arg type="ai" direction="in"/><arg type="ai" direction="out"/>
<arg type="ai" direction="out"/></method>
</interface></node>"#;

pub struct Tray {
    /// Le nom de l'app, pour le bureau.
    id: &'static str,
    /// Celui de l'icône. Quitté, elle s'en va.
    name: String,
    bus: RefCell<Option<DBusConnection>>,
    wanted: Cell<bool>,
    owned: RefCell<Option<gio::OwnerId>>,
    token: RefCell<Option<String>>,
    open: Box<dyn Fn(Option<String>)>,
    quit: Box<dyn Fn()>,
}

impl Tray {
    /// `open` reçoit de quoi passer devant les autres fenêtres.
    pub fn new(
        id: &'static str,
        open: impl Fn(Option<String>) + 'static,
        quit: impl Fn() + 'static,
    ) -> Rc<Self> {
        let tray = Rc::new(Self {
            id,
            name: format!("org.kde.StatusNotifierItem-{}-1", std::process::id()),
            bus: RefCell::default(),
            wanted: Cell::default(),
            owned: RefCell::default(),
            token: RefCell::default(),
            open: Box::new(open),
            quit: Box::new(quit),
        });
        let working = tray.clone();
        glib::spawn_future_local(async move {
            let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else { return };
            if working.offer(&bus).is_ok() {
                working.bus.replace(Some(bus));
                working.settle();
            }
        });
        tray
    }

    pub fn show(self: &Rc<Self>, wanted: bool) {
        if self.wanted.replace(wanted) != wanted {
            self.settle();
        }
    }

    fn settle(self: &Rc<Self>) {
        let Some(bus) = self.bus.borrow().clone() else { return };
        if !self.wanted.get() {
            if let Some(owned) = self.owned.take() {
                gio::bus_unown_name(owned);
            }
            return;
        }
        if self.owned.borrow().is_some() {
            return;
        }
        let tray = Rc::downgrade(self);
        let owned = gio::bus_own_name_on_connection(
            &bus,
            &self.name,
            gio::BusNameOwnerFlags::NONE,
            move |bus, _| {
                if let Some(tray) = tray.upgrade() {
                    tray.register(&bus);
                }
            },
            |_, _| {},
        );
        self.owned.replace(Some(owned));
    }

    /// Demande sa place à la barre, s'il y en a une.
    fn register(&self, bus: &DBusConnection) {
        if self.owned.borrow().is_none() {
            return;
        }
        let asked = bus.call_future(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            WATCHER,
            "RegisterStatusNotifierItem",
            Some(&(self.name.as_str(),).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            -1,
        );
        glib::spawn_future_local(async move {
            let _ = asked.await;
        });
    }

    fn offer(self: &Rc<Self>, bus: &DBusConnection) -> Result<(), glib::Error> {
        let kind = |xml| {
            let node = DBusNodeInfo::for_xml(xml)?;
            let first = node.interfaces().first().cloned();
            first.ok_or_else(|| glib::Error::new(gio::IOErrorEnum::NotFound, "interface"))
        };
        let (told, asked) = (self.clone(), self.clone());
        bus.register_object(ITEM, &kind(ITEM_KIND)?)
            .property(move |_, _, _, _, what| told.about(what))
            .method_call(move |_, _, _, _, what, given, call| {
                match what {
                    "ProvideXdgActivationToken" => {
                        let token = given.get::<(String,)>().map(|(token,)| token);
                        asked.token.replace(token);
                    }
                    "Activate" | "SecondaryActivate" => (asked.open)(asked.token.take()),
                    // Le menu est à la barre de le dessiner.
                    _ => {}
                }
                call.return_value(None);
            })
            .build()?;
        let chosen = self.clone();
        bus.register_object(MENU, &kind(MENU_KIND)?)
            .property(|_, _, _, _, what| match what {
                "Version" => 3_u32.to_variant(),
                "TextDirection" => "ltr".to_variant(),
                "Status" => "normal".to_variant(),
                _ => Vec::<String>::new().to_variant(),
            })
            .method_call(move |_, _, _, _, what, given, call| {
                let answer = chosen.menu(what, &given);
                call.return_value(answer.as_ref());
            })
            .build()?;
        // Une barre relancée ne se souvient de personne.
        let tray = Rc::downgrade(self);
        let _ = gio::bus_watch_name_on_connection(
            bus,
            WATCHER,
            gio::BusNameWatcherFlags::NONE,
            move |bus, _, _| {
                if let Some(tray) = tray.upgrade() {
                    tray.register(&bus);
                }
            },
            |_, _| {},
        );
        Ok(())
    }

    fn about(&self, what: &str) -> Variant {
        match what {
            "Category" => "Communications".to_variant(),
            "Id" => self.id.to_variant(),
            "Title" => words::APP_NAME.to_variant(),
            "Status" => "Active".to_variant(),
            "WindowId" => 0_i32.to_variant(),
            "IconPixmap" => picture().to_variant(),
            "ToolTip" => ("", Vec::<Picture>::new(), words::APP_NAME, "").to_variant(),
            "ItemIsMenu" => false.to_variant(),
            "Menu" => glib::variant::ObjectPath::try_from(MENU)
                .map_or_else(|_| "".to_variant(), |path| path.to_variant()),
            _ => "".to_variant(),
        }
    }

    fn menu(&self, what: &str, given: &Variant) -> Option<Variant> {
        Some(match what {
            "GetLayout" => {
                let (from, ..) = given.get::<(i32, i32, Vec<String>)>()?;
                let below: Vec<Variant> = if from == 0 {
                    [OPEN, QUIT]
                        .map(|one| (one, line(one), Vec::<Variant>::new()).to_variant())
                        .into()
                } else {
                    Vec::new()
                };
                (1_u32, (from, line(from), below)).to_variant()
            }
            "GetGroupProperties" => {
                let (asked, _) = given.get::<(Vec<i32>, Vec<String>)>()?;
                let asked = if asked.is_empty() { vec![0, OPEN, QUIT] } else { asked };
                let all: Vec<_> = asked.into_iter().map(|one| (one, line(one))).collect();
                (all,).to_variant()
            }
            "GetProperty" => {
                let (one, name) = given.get::<(i32, String)>()?;
                let value = line(one).remove(name.as_str());
                (value.unwrap_or_else(|| "".to_variant()),).to_variant()
            }
            "Event" => {
                let (one, event, ..) = given.get::<(i32, String, Variant, u32)>()?;
                self.chosen(one, &event);
                return None;
            }
            "EventGroup" => {
                let (all,) = given.get::<(Vec<(i32, String, Variant, u32)>,)>()?;
                all.iter().for_each(|(one, event, ..)| self.chosen(*one, event));
                (Vec::<i32>::new(),).to_variant()
            }
            "AboutToShow" => (false,).to_variant(),
            "AboutToShowGroup" => (Vec::<i32>::new(), Vec::<i32>::new()).to_variant(),
            _ => return None,
        })
    }

    fn chosen(&self, one: i32, event: &str) {
        match one {
            OPEN if event == "clicked" => (self.open)(self.token.take()),
            QUIT if event == "clicked" => (self.quit)(),
            _ => {}
        }
    }
}

/// Une ligne du menu. 0 : le menu lui-même.
fn line(one: i32) -> HashMap<&'static str, Variant> {
    match one {
        OPEN => HashMap::from([("label", words::OPEN.to_variant())]),
        QUIT => HashMap::from([("label", words::QUIT.to_variant())]),
        _ => HashMap::from([("children-display", "submenu".to_variant())]),
    }
}

/// Largeur, hauteur, puis les points : opacité, rouge, vert et bleu.
type Picture = (i32, i32, Vec<u8>);

fn picture() -> Vec<Picture> {
    let Ok(icon) = image::load_from_memory(ICON) else { return Vec::new() };
    let icon = icon.into_rgba8();
    let points = icon.pixels().flat_map(|point| {
        let [red, green, blue, seen] = point.0;
        [seen, red, green, blue]
    });
    vec![(icon.width() as i32, icon.height() as i32, points.collect())]
}
