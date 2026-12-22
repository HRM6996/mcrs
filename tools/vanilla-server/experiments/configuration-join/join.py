"""Runs the experiments of the join from the configuration phase on one vanilla server.

usage: MINECRAFT_EULA=true python3 -I join.py SERVER_JAR PACKETS_JSON OUT_DIR [CASE ...]

The script writes OUT_DIR/events.txt. A line of a client holds the time in seconds from the start
of the script, the experiment, the client, the direction, the state and the packet name.
"""
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import threading
import time
import uuid

here = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("bot", here / "../translation-776/bot.py")
bot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bot)

PORT = int(os.environ.get("BOT_PORT", "25873"))
PROTOCOL = 778
STATES = {bot.HANDSHAKE: "handshake", bot.LOGIN: "login", bot.CONFIGURATION: "configuration", bot.PLAY: "play"}
SILENT = {
    "registry_data", "level_chunk_with_light", "light_update", "add_entity", "set_entity_data",
    "update_attributes", "move_entity_pos", "move_entity_pos_rot", "move_entity_rot", "rotate_head",
    "set_entity_motion", "remove_entities", "block_update", "section_blocks_update",
    "forget_level_chunk", "entity_position_sync", "teleport_entity", "set_equipment", "sound",
    "level_event", "entity_event", "chunk_batch_start", "chunk_batch_finished",
    "chunk_batch_received", "set_time",
}

origin = time.monotonic()
lock = threading.Lock()


class Report:
    def __init__(self, path):
        self.file = open(path, "w", buffering=1)
        self.case = "-"

    def line(self, *words):
        with lock:
            self.file.write(f"{time.monotonic() - origin:8.2f} " + " ".join(str(w) for w in words) + "\n")


class Client(threading.Thread):
    """Holds the answer to each packet named in `holds` until `release`."""

    def __init__(self, report, packets, name, holds=()):
        super().__init__(daemon=True)
        self.report, self.player, self.case = report, name, report.case
        self.bot = bot.Bot(PORT, PROTOCOL, packets, os.devnull, name)
        self.holds, self.held, self.seen = set(holds), {}, []
        self.closing = False
        self.ended = threading.Event()
        send = self.bot.send

        def logged_send(packet, body=b""):
            if packet not in SILENT:
                self.log("->", STATES[self.bot.state], packet)
            send(packet, body)

        self.bot.send = logged_send
        self.start()

    def log(self, *words):
        self.report.line(self.case, self.player, *words)

    def detail(self, name, body):
        if name == "disconnect":
            return re.sub(rb"[^\x20-\x7e]+", b" ", body).decode()
        if name == "player_position":
            _, pos = bot.read_varint(body, 0)
            return struct.unpack_from(">ddd", body, pos)
        if name == "keep_alive":
            return struct.unpack(">q", body)[0]
        return ""

    def run(self):
        b = self.bot
        try:
            b.send("intention", bot.varint(PROTOCOL) + bot.string("localhost") + struct.pack(">H", 25565) + bot.varint(2))
            b.state = bot.LOGIN
            b.send("hello", bot.string(self.player) + uuid.uuid4().bytes)
            while not self.closing:
                for packet in b.receive():
                    name, body = b.name_of(packet)
                    state = STATES[b.state]
                    if name not in SILENT:
                        self.log("<-", state, name, self.detail(name, body))
                    if name in self.holds and b.state == bot.CONFIGURATION:
                        self.held[name] = packet
                    else:
                        b.handle(packet, True)
                    self.seen.append((state, name))
                for name in [n for n in list(self.held) if n not in self.holds]:
                    b.handle(self.held.pop(name), True)
            self.log("closes the connection")
        except (EOFError, OSError) as error:
            self.log("the connection ended:", type(error).__name__)
        b.sock.close()
        self.ended.set()

    def release(self, name):
        self.holds.discard(name)

    def leave(self):
        self.closing = True
        self.ended.wait(20)

    def wait(self, name, seconds=400):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if any(n == name for _, n in self.seen):
                return True
            if self.ended.is_set():
                return False
            time.sleep(0.02)
        self.log("no", name, "in", seconds, "s")
        return False


class Server:
    def __init__(self, report, jar, work):
        self.report = report
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        self.work = work
        (work / "eula.txt").write_text("eula=true\n")
        (work / "codeofconduct").mkdir()
        (work / "codeofconduct/en_us.txt").write_text("Be kind.\n")
        (work / "server.properties").write_text(
            "online-mode=false\nnetwork-compression-threshold=-1\nserver-ip=127.0.0.1\n"
            f"server-port={PORT}\nlevel-seed=42\ngamemode=creative\nview-distance=4\nsimulation-distance=4\n"
            "spawn-protection=0\nenforce-secure-profile=false\nmax-players=1\nenable-code-of-conduct=true\n"
            "white-list=false\nresource-pack=http://127.0.0.1:9/none.zip\nmax-tick-time=-1\n")
        self.process = subprocess.Popen(
            ["java", "-Xmx3G", "-jar", str(jar), "nogui"], cwd=work, text=True,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.lines = []
        threading.Thread(target=self.read, daemon=True).start()
        try:
            self.wait("Done (", 900)
        except BaseException:
            self.end()
            raise

    def end(self):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(120)

    def read(self):
        for line in self.process.stdout:
            self.lines.append(line)
            self.report.line(self.report.case, "server", line.rstrip())

    def wait(self, text, seconds=120, start=0):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if any(text in line for line in self.lines[start:]):
                return
            if self.process.poll() is not None:
                raise SystemExit("the server exited")
            time.sleep(0.05)
        raise SystemExit(f"no '{text}' in the log")

    def run(self, command):
        self.report.line(self.report.case, "console", command)
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def settle(self):
        start = len(self.lines)
        self.run("seed")
        self.wait("Seed:", 300, start)

    def probe(self, x, z):
        """Asks for a block of the columns 0, 3, 4 and 5 columns from the block column (x, z)."""
        cx, cz = x >> 4, z >> 4
        for d in (0, 3, 4, 5):
            for sign in (1, -1) if d else (1,):
                self.run(f"execute if block {(cx + sign * d) * 16 + 8} 319 {(cz + sign * d) * 16 + 8} air")
        self.settle()


def player_file(server, name):
    raw = bytearray(hashlib.md5(("OfflinePlayer:" + name).encode()).digest())
    raw[6], raw[8] = raw[6] & 0x0F | 0x30, raw[8] & 0x3F | 0x80
    return server.work / "world/players/data" / f"{uuid.UUID(bytes=bytes(raw))}.dat"


def main():
    if os.environ.get("MINECRAFT_EULA") != "true":
        raise SystemExit("set MINECRAFT_EULA=true to accept the Minecraft EULA")
    jar = pathlib.Path(sys.argv[1]).resolve()
    packets = json.load(open(sys.argv[2]))
    out = pathlib.Path(sys.argv[3]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    report = Report(out / "events.txt")
    server = Server(report, jar, out / "server")

    def client(name, *holds):
        return Client(report, packets, name, holds)

    wanted = sys.argv[4:]

    def case(name):
        report.case = name
        return not wanted or name in wanted

    try:
        if case("order"):
            new = client("cfgj_new", "code_of_conduct", "resource_pack_push")
            new.wait("code_of_conduct")
            time.sleep(3)
            new.release("code_of_conduct")
            new.wait("resource_pack_push")
            time.sleep(3)
            new.release("resource_pack_push")
            new.wait("player_position")
            time.sleep(3)

            report.case = "saved"
            server.run("tp cfgj_new 200000 200 200000")
            server.run("kick cfgj_new")
            new.ended.wait(60)
            server.settle()
            saved = client("cfgj_new", "finish_configuration")
            saved.wait("finish_configuration")
            time.sleep(6)
            server.probe(200000, 200000)
            saved.release("finish_configuration")
            saved.wait("player_position")
            time.sleep(1)
            saved.leave()

        if case("held"):
            server.run("gamerule respawn_radius 0")
            server.run("setworldspawn 100000 100 100000")
            server.settle()
            far = client("cfgj_far", "finish_configuration")
            far.wait("update_tags")
            server.probe(100000, 100000)
            far.wait("finish_configuration")
            time.sleep(6)
            server.probe(100000, 100000)
            server.run("fill 99999 -60 99999 100001 319 100001 stone")
            server.run("setworldspawn 0 100 0")
            server.settle()
            far.release("finish_configuration")
            far.wait("player_position")
            time.sleep(20)
            far.leave()

        if case("silent"):
            server.run("setworldspawn 300000 100 300000")
            server.settle()
            silent = client("cfgj_silent", "finish_configuration")
            silent.wait("finish_configuration")
            silent.ended.wait(90)
            time.sleep(4)
            server.probe(300000, 300000)
            report.line("silent", "player file exists:", player_file(server, "cfgj_silent").exists())
            server.run("setworldspawn 0 100 0")

        if case("keep_alive"):
            mute = client("cfgj_mute", "select_known_packs", "keep_alive")
            answering = client("cfgj_answers", "select_known_packs")
            wrong = client("cfgj_wrong", "select_known_packs", "keep_alive")
            mute.wait("select_known_packs")
            time.sleep(8)
            mute.bot.send("custom_payload", bot.string("minecraft:brand") + bot.string("vanilla"))
            wrong.wait("keep_alive")
            wrong.bot.send("keep_alive", struct.pack(">q", 1))
            mute.ended.wait(90)
            time.sleep(20)
            answering.leave()

        if case("checks"):
            banned = client("cfgj_banned", "finish_configuration")
            listed = client("cfgj_unlisted", "finish_configuration")
            one = client("cfgj_twice", "finish_configuration")
            two = client("cfgj_twice", "finish_configuration")
            for c in (banned, listed, one, two):
                c.wait("finish_configuration")
            server.run("ban cfgj_banned")
            server.settle()
            banned.release("finish_configuration")
            banned.ended.wait(20)
            server.run("whitelist on")
            server.settle()
            listed.release("finish_configuration")
            listed.ended.wait(20)
            server.run("whitelist off")
            server.settle()
            one.release("finish_configuration")
            one.wait("player_position")
            two.release("finish_configuration")
            two.ended.wait(20)
            one.leave()
            server.settle()

        if case("full"):
            first = client("cfgj_first", "finish_configuration")
            second = client("cfgj_second", "finish_configuration")
            first.wait("finish_configuration")
            second.wait("finish_configuration")
            first.release("finish_configuration")
            first.wait("player_position")
            second.release("finish_configuration")
            second.ended.wait(20)
            first.leave()

        if case("early"):
            early = client("cfgj_early", "select_known_packs")
            early.wait("select_known_packs")
            early.bot.send("finish_configuration")
            early.ended.wait(20)

        if case("gone"):
            server.run("setworldspawn 400000 100 400000")
            server.settle()
            gone = client("cfgj_gone")
            gone.wait("resource_pack_push")
            time.sleep(0.3)
            gone.leave()
            time.sleep(4)
            server.probe(400000, 400000)
            report.line("gone", "player file exists:", player_file(server, "cfgj_gone").exists())

        if case("stop"):
            packs = client("cfgj_packs", "select_known_packs")
            packs.wait("select_known_packs")
            server.run("setworldspawn 500000 100 500000")
            server.settle()
            search = client("cfgj_search")
            search.wait("resource_pack_push")
            time.sleep(0.3)
            server.run("stop")
            packs.ended.wait(200)
            search.ended.wait(200)
            server.process.wait(300)
            report.line("stop", "the server exited")
    finally:
        server.end()


main()
