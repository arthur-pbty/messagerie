"""Se sert de l'app comme une personne aveugle le ferait : par ce qu'elle dit d'elle-même.

Un ordre par ligne, en JSON ; une réponse par ligne. Lancé par run.sh."""

import json
import pathlib
import shutil
import subprocess
import sys
import time

import gi

sys.dont_write_bytecode = True
from mouse import RIGHT, Mouse  # noqa: E402

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib  # noqa: E402

LONGEST = 10
app = None
giver = None
mouse = None
beside = None
absent = []


def everything(node, depth=0):
    if node is None or depth > 60:
        return
    try:
        if depth > 1 and not node.get_state_set().contains(Atspi.StateType.SHOWING):
            return
        yield node
        for index in range(node.get_child_count()):
            yield from everything(node.get_child_at_index(index), depth + 1)
    except GLib.Error:
        return


def shown():
    root = Atspi.get_desktop(0)
    root.clear_cache()
    for index in range(root.get_child_count()):
        yield from everything(root.get_child_at_index(index))


def told(node):
    try:
        name = node.get_name() or ""
        if not name and node.get_text_iface():
            name = Atspi.Text.get_text(node, 0, -1)
        return name
    except GLib.Error:
        return ""


def acts(node):
    try:
        return node.get_action_iface() and node.get_n_actions() > 0
    except GLib.Error:
        return False


def find(text, acting=False):
    for node in shown():
        if told(node) == text and (not acting or acts(node)):
            return node
    return None


def until(what, found, longest=LONGEST):
    end = time.monotonic() + longest
    while True:
        seen = found()
        if seen:
            return seen
        if time.monotonic() > end:
            texts = [one for one in map(told, shown()) if one]
            raise AssertionError(f"jamais vu : {what}. À l'écran : {texts}")
        time.sleep(0.05)


def last(text):
    return next((one for one in reversed(list(shown())) if told(one) == text and acts(one)
                 and one.get_role() != Atspi.Role.LABEL), None)


def menu(text):
    """Ouvre le menu du message qui dit cela : son bouton est caché tant que rien ne le survole."""
    def done():
        for node in reversed([one for one in shown() if told(one) == text]):
            line = node
            while line and line.get_role() != Atspi.Role.LIST_ITEM:
                line = line.get_parent()
            for one in everything(line, 2) if line else []:
                if told(one) == "Actions" and acts(one):
                    return one.do_action(0)
        return False

    until(f"le menu de « {text} »", done)


def click(text, finder=lambda text: find(text, acting=True)):
    def done():
        node = finder(text)
        states = node and node.get_state_set()
        if not states or not states.contains(Atspi.StateType.SENSITIVE):
            return False
        return node.do_action(0)

    until(f"le bouton « {text} »", done)


def held():
    """Ce qui a le clavier."""
    for node in shown():
        if node.get_state_set().contains(Atspi.StateType.FOCUSED):
            return told(node)
    return None


def reach(name):
    """Passe de l'un à l'autre jusqu'à ce qui commence ainsi."""
    until(f"« {name} »", lambda: begins(name))
    path = []

    def reached():
        path.append(held())
        if (path[-1] or "").startswith(name):
            return True
        subprocess.run(["wtype", "-k", "Tab"], check=True)
        time.sleep(0.05)
        return False

    try:
        until(f"le clavier sur « {name} »", reached)
    except AssertionError as error:
        raise AssertionError(f"{error}. Le clavier est passé par {path[:12]}") from None


def write(name, text):
    reach(name)
    if text:
        subprocess.run(["wtype", text], check=True)


def able(name):
    node = until(f"« {name} »", lambda: find(name, acting=True))
    return node.get_state_set().contains(Atspi.StateType.SENSITIVE)


def begins(start):
    """La ligne dont le nom commence ainsi, à l'écran."""
    return next((node for node in shown() if told(node).startswith(start)), None)


def place(text):
    """Où est ce texte dans la fenêtre : gauche, haut, largeur, hauteur."""
    # Le dernier : la liste de gauche redit parfois la même chose.
    box = [node for node in shown() if told(node) == text][-1].get_extents(Atspi.CoordType.WINDOW)
    return [box.x, box.y, box.width, box.height]


def size():
    tree = subprocess.run(["swaymsg", "-t", "get_outputs", "-r"], check=True, capture_output=True)
    mode = json.loads(tree.stdout)[0]["rect"]
    return mode["width"], mode["height"]


def is_inside(text):
    if not find(text):
        return False
    (x, y, width, height), (all_width, all_height) = place(text), size()
    return x >= 0 and y >= 0 and x + width <= all_width and y + height <= all_height


def value(field):
    def entry():
        for node in shown():
            states = node.get_state_set()
            if told(node) == field and states.contains(Atspi.StateType.FOCUSABLE):
                return node
        return None

    node = until(f"le champ « {field} »", entry)
    return Atspi.Text.get_text(node, 0, -1)


def windows():
    tree = subprocess.run(["swaymsg", "-t", "get_tree", "-r"], check=True, capture_output=True)
    waiting, count = [json.loads(tree.stdout)], 0
    while waiting:
        node = waiting.pop()
        count += node.get("pid") is not None
        waiting += node.get("nodes", []) + node.get("floating_nodes", [])
    return count


def downloads():
    return pathlib.Path.home() / "Downloads"


def color(name, x, y):
    boxes = [one.get_extents(Atspi.CoordType.WINDOW) for one in shown() if told(one) == name]
    boxes = [one for one in boxes if one.width > 0]
    if not boxes:
        return None
    box = boxes[-1]
    return pixel(int(box.x + box.width * float(x)), int(box.y + box.height * float(y)))


def pixel(x, y):
    at = f"{x},{y} 1x1"
    seen = subprocess.run(["grim", "-t", "ppm", "-g", at, "-"], check=True, capture_output=True)
    return list(seen.stdout[-3:])


def drag(path):
    """Une autre fenêtre à droite, d'où tirer ce fichier avec la souris."""
    global giver
    giver = subprocess.Popen(["python3", str(pathlib.Path(__file__).with_name("giver.py")), path],
                             stdout=sys.stderr)
    until("la fenêtre qui donne", lambda: find("À tirer"))
    time.sleep(0.5)
    width, height = size()
    hand = pointer()
    hand.move(width * 3 // 4, height // 2)
    hand.press()
    for step in range(1, 21):
        hand.move(width * 3 // 4 - step * width // 40, height // 2)


def pointer():
    global mouse
    mouse = mouse or Mouse(size())
    return mouse


def start_beside():
    """Les notifications et la barre, que ce bureau n'a pas sinon."""
    global beside
    script = str(pathlib.Path(__file__).with_name("bureau.py"))
    beside = subprocess.Popen(["python3", script, *absent], stdout=sys.stderr)

    def there():
        try:
            ask_beside("sounds")
            return True
        except GLib.Error:
            return False

    until("le bureau", there)


def ask_beside(what, which=""):
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    told = bus.call_sync("essai.Bureau", "/", "essai.Bureau", "Do",
                         GLib.Variant("(ss)", (what, which)), None, 0, 10_000, None)
    return json.loads(told.unpack()[0])


def obey(order):
    global app
    act, given = order["act"], order.get("given", [])
    if act == "launch":
        # La taille des lettres se règle dans le bureau, pas dans l'app. GTK la reçoit ici
        # par son fichier : le bureau d'essai n'a pas le portail qui la donne d'habitude.
        for one in given:
            if one.startswith("LETTERS="):
                kept = pathlib.Path.home() / ".config/gtk-4.0/settings.ini"
                kept.parent.mkdir(parents=True, exist_ok=True)
                dpi = int(float(one[8:]) * 96 * 1024)
                kept.write_text(f"[Settings]\ngtk-xft-dpi={dpi}\n")
            if one.startswith("NOTIFIES=") and not beside:
                absent[:] = [one[9:]]
                start_beside()
        app = subprocess.Popen(given, stdout=sys.stderr)
    elif act == "relaunch":
        return subprocess.run(given, stdout=sys.stderr, timeout=LONGEST).returncode
    elif act == "see":
        until(given[0], lambda: find(given[0]))
    elif act == "wait":
        # L'app d'essai chiffre lentement les gros fichiers.
        until(given[0], lambda: find(given[0]), 60)
    elif act == "place":
        until(given[0], lambda: find(given[0]))
        return place(given[0])
    elif act == "over":
        x, y, width, height = place(given[0])
        pointer().move(x + width // 2, y + height // 2)
    elif act == "right_click":
        x, y, width, height = place(given[0])
        pointer().move(x + width // 2, y + height // 2)
        pointer().click(RIGHT)
    elif act == "gone":
        until(f"la fin de « {given[0]} »", lambda: not find(given[0]))
    elif act == "has":
        return find(given[0]) is not None
    elif act == "click":
        click(given[0])
    elif act == "answer":
        click(given[0], last)
    elif act == "menu":
        menu(given[0])
    elif act == "write":
        write(*given)
    elif act == "reach":
        reach(given[0])
    elif act == "tick":
        reach(given[0])
        subprocess.run(["wtype", "-k", "space"], check=True)
    elif act == "press":
        subprocess.run(["wtype", *given], check=True)
    elif act == "focused":
        try:
            until(f"le clavier sur « {given[0]} »", lambda: held() == given[0])
        except AssertionError as error:
            raise AssertionError(f"{error}. Le clavier est sur « {held()} »") from None
    elif act == "picture":
        # Le temps que les mouvements finissent.
        time.sleep(0.6)
        subprocess.run(["grim", given[0]], check=True)
    elif act == "windows":
        return windows()
    elif act == "begins":
        return told(until(f"une ligne « {given[0]}… »", lambda: begins(given[0])))
    elif act == "open_line":
        reach(given[0])
        subprocess.run(["wtype", "-k", "Return"], check=True)
    elif act == "inside":
        until(f"« {given[0]} » en entier dans la fenêtre", lambda: is_inside(given[0]))
    elif act == "held":
        return held()
    elif act == "value":
        until(f"« {given[1]} » dans le champ", lambda: value(given[0]) == given[1])
    elif act == "read":
        return until(f"quelque chose dans « {given[0]} »", lambda: value(given[0]))
    elif act == "resize":
        sway = ["swaymsg", f"output HEADLESS-1 resolution {given[0]}"]
        subprocess.run(sway, check=True, stdout=sys.stderr)
        time.sleep(0.5)
    elif act == "sway":
        subprocess.run(["swaymsg", given[0]], check=True, stdout=sys.stderr)
        # Le temps que l'app l'apprenne.
        time.sleep(0.5)
    elif act == "able":
        return able(given[0])
    elif act == "ticked":
        def ticked():
            node = find(given[0])
            return node and node.get_state_set().contains(Atspi.StateType.CHECKED)

        until(f"« {given[0]} » coché", ticked)
    elif act == "texts":
        return [one for one in map(told, shown()) if one]
    elif act == "count":
        until(f"{given[1]} fois « {given[0]} »", lambda: len(
            [one for one in shown() if told(one) == given[0]]) >= int(given[1]))
    elif act == "pick":
        until("la fenêtre des fichiers", lambda: windows() > 1)
        time.sleep(0.5)
        subprocess.run(["wtype", given[0]], check=True)
        time.sleep(0.3)
        subprocess.run(["wtype", "-k", "Return"], check=True)
        until("la fin de la fenêtre des fichiers", lambda: windows() == 1)
    elif act == "clip":
        with open(given[1], "rb") as what:
            subprocess.run(["wl-copy", "--type", given[0]], stdin=what, check=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    elif act == "drag":
        drag(given[0])
    elif act == "drop":
        pointer().release()
        time.sleep(0.5)
        giver.kill()
        giver.wait()
        until("une seule fenêtre", lambda: windows() == 1)
    elif act == "colored":
        wanted = [int(one) for one in given[3:]]
        seen = []

        def near():
            seen[:] = color(*given[:3]) or []
            return seen and all(abs(a - b) < 60 for a, b in zip(seen, wanted))

        try:
            until(f"la couleur {wanted} sur « {given[0]} »", near)
        except AssertionError as error:
            raise AssertionError(f"vu : {seen}. {error}") from None
    elif act == "pixel":
        wanted = [int(one) for one in given[2:]]
        until(f"la couleur {wanted} en {given[:2]}", lambda: pixel(*given[:2]) == wanted)
    elif act == "downloaded":
        path = downloads() / given[0]
        until(f"{given[0]} dans les téléchargements", path.exists, 60)
        until("« Enregistré »", lambda: begins("Enregistré dans"), 60)
        shutil.copyfile(path, given[1])
        return path.stat().st_mode & 0o777
    elif act == "copied":
        return subprocess.run(["wl-paste", "-n"], capture_output=True, text=True).stdout
    elif act == "close":
        subprocess.run(["swaymsg", "[title=.*] kill"], check=True, stdout=sys.stderr)
        return app.wait(LONGEST)
    elif act == "leave":
        subprocess.run(["swaymsg", "[title=.*] kill"], check=True, stdout=sys.stderr)
    elif act == "choose":
        # La liste dit aussi le dernier message : c'est celui de la discussion qu'il faut.
        found = [one for one in shown() if told(one) == given[0]]
        assert any(Atspi.Text.add_selection(one, 0, int(given[1])) or
                   Atspi.Text.set_selection(one, 0, 0, int(given[1])) for one in reversed(found))
    elif act == "place":
        return place(given[0])
    elif act == "wake":
        # Le vrai bus du système n'est pas là : celui du bureau d'essai en tient lieu.
        bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        said = GLib.Variant("(b)", (False,))
        login = "org.freedesktop.login1"
        Gio.bus_own_name_on_connection(bus, login, Gio.BusNameOwnerFlags.NONE, None, None)
        until("le nom du système", lambda: bus.call_sync(
            "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "NameHasOwner",
            GLib.Variant("(s)", (login,)), None, 0, 1000, None).unpack()[0])
        path = "/org/freedesktop/login1"
        bus.emit_signal(None, path, f"{login}.Manager", "PrepareForSleep", said)
        bus.flush_sync()
    elif act == "beside":
        return ask_beside(*given)
    elif act == "notified":
        wanted, seen = json.loads(given[0]), []

        def same():
            seen[:] = ask_beside("shown")
            return seen == wanted

        try:
            until("les notifications", same)
            # Rien ne vient juste après.
            time.sleep(0.4)
            assert same()
        except AssertionError as error:
            raise AssertionError(f"attendu : {wanted}, vu : {seen}. {error}") from None
    elif act == "restart_beside":
        beside.kill()
        beside.wait()
        time.sleep(0.5)
        start_beside()
        time.sleep(0.5)
    elif act == "shut":
        subprocess.run(["swaymsg", "[title=.*] kill"], check=True, stdout=sys.stderr)
        until("la fenêtre fermée", lambda: windows() == 0)
        time.sleep(0.5)
        assert app.poll() is None, "l'app s'est arrêtée"
    elif act == "over_with":
        return app.wait(LONGEST)
    elif act == "terminate":
        app.terminate()
        return app.wait(LONGEST)
    elif act == "home":
        return str(pathlib.Path.home())
    elif act == "kill":
        app.kill()
        app.wait()
    else:
        raise AssertionError(f"ordre inconnu : {act}")
    return None


for line in sys.stdin:
    try:
        answer = {"ok": obey(json.loads(line))}
    except Exception as error:  # noqa: BLE001 : tout se dit à l'essai
        answer = {"error": f"{type(error).__name__}: {error}"}
    print(json.dumps(answer), flush=True)
for one in (app, beside):
    if one and one.poll() is None:
        one.kill()
        one.wait()
