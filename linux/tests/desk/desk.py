"""Se sert de l'app comme une personne aveugle le ferait : par ce qu'elle dit d'elle-même.

Un ordre par ligne, en JSON ; une réponse par ligne. Lancé par run.sh."""

import json
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

LONGEST = 10
app = None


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


def until(what, found):
    end = time.monotonic() + LONGEST
    while True:
        seen = found()
        if seen:
            return seen
        if time.monotonic() > end:
            texts = [one for one in map(told, shown()) if one]
            raise AssertionError(f"jamais vu : {what}. À l'écran : {texts}")
        time.sleep(0.05)


def click(text):
    def done():
        node = find(text, acting=True)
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
    until(f"« {name} »", lambda: find(name))

    def reached():
        if held() == name:
            return True
        subprocess.run(["wtype", "-k", "Tab"], check=True)
        time.sleep(0.05)
        return False

    until(f"le clavier sur « {name} »", reached)


def write(name, text):
    reach(name)
    if text:
        subprocess.run(["wtype", text], check=True)


def able(name):
    node = until(f"« {name} »", lambda: find(name, acting=True))
    return node.get_state_set().contains(Atspi.StateType.SENSITIVE)


def windows():
    tree = subprocess.run(["swaymsg", "-t", "get_tree", "-r"], check=True, capture_output=True)
    waiting, count = [json.loads(tree.stdout)], 0
    while waiting:
        node = waiting.pop()
        count += node.get("pid") is not None
        waiting += node.get("nodes", []) + node.get("floating_nodes", [])
    return count


def obey(order):
    global app
    act, given = order["act"], order.get("given", [])
    if act == "launch":
        app = subprocess.Popen(given, stdout=sys.stderr)
    elif act == "relaunch":
        return subprocess.run(given, stdout=sys.stderr, timeout=LONGEST).returncode
    elif act == "see":
        until(given[0], lambda: find(given[0]))
    elif act == "gone":
        until(f"la fin de « {given[0]} »", lambda: not find(given[0]))
    elif act == "has":
        return find(given[0]) is not None
    elif act == "click":
        click(given[0])
    elif act == "write":
        write(*given)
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
    elif act == "able":
        return able(given[0])
    elif act == "texts":
        return [one for one in map(told, shown()) if one]
    elif act == "copied":
        return subprocess.run(["wl-paste", "-n"], capture_output=True, text=True).stdout
    elif act == "close":
        subprocess.run(["swaymsg", "[title=.*] kill"], check=True, stdout=sys.stderr)
        return app.wait(LONGEST)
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
if app and app.poll() is None:
    app.kill()
    app.wait()
