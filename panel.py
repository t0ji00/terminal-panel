#!/usr/bin/env python3
"""Panel izquierdo para Terminal (se abre con el comando `panel`).

Solo biblioteca estándar. Espera teclas sin sondear: en reposo no usa CPU.
Nunca ejecuta nada a partir del nombre de un archivo; las rutas van escapadas.
"""
import curses
import datetime
import json
import locale
import os
import re
import resource
import select
import shlex
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import textwrap
import threading
import time
import unicodedata

CASA = os.path.expanduser("~")
DIR = os.path.dirname(os.path.abspath(__file__))
COMANDOS = os.path.join(DIR, "comandos.json")
HISTORIAL = os.environ.get("PANEL_HISTORIAL", os.path.join(CASA, ".zsh_history"))
YO = os.environ.get("TMUX_PANE", "")
ANCHO = 34
APARTAR = "\x1b[990~"  # widget de ~/.zshrc: aparta lo que haya a medio escribir
# Tipos que ejecutan, instalan, configuran o llevan a otro sitio al abrirse.
PELIGROSOS = (".app", ".command", ".tool", ".terminal", ".workflow", ".action", ".shortcut", ".scpt", ".scptd",
              ".applescript", ".py", ".pyw", ".jar", ".jnlp", ".pkg", ".mpkg", ".dmg", ".prefpane", ".saver",
              ".webloc", ".inetloc", ".fileloc", ".ftploc", ".afploc", ".vncloc", ".url", ".mobileconfig",
              ".configprofile")
CABECERAS = {  # primeros bytes -> qué es
    b"#!": "Es un script ejecutable.",
    b"book\0\0\0\0mark": "Es un alias: no sé a qué apunta.",
    **{m: "Es un programa." for m in (b"\xfe\xed\xfa\xce", b"\xfe\xed\xfa\xcf", b"\xce\xfa\xed\xfe", b"\xcf\xfa\xed\xfe",
                                       b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca", b"\xca\xfe\xba\xbf", b"\xbf\xba\xfe\xca")},
}
SECCIONES = ["Carp", "Cmds", "Mód", "Git", "Más", "Micro"]
TITULOS = ["Carpetas", "Comandos", "Módulos", "Git", "Accesos", "Microsoft"]


# ---------- utilidades ----------
def correr(args, segundos=10, **kw):
    """Ejecuta sin shell y devuelve (código, salida, error) como texto."""
    try:
        r = subprocess.run(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                           stderr=subprocess.PIPE, timeout=segundos, **kw)
        return r.returncode, os.fsdecode(r.stdout), os.fsdecode(r.stderr)
    except FileNotFoundError:
        return 127, "", "no está instalado"
    except subprocess.TimeoutExpired:
        return 124, "", "tardó demasiado"
    except OSError as e:
        return 1, "", str(e)


def limpio(s):
    """Texto apto para mostrar: sin caracteres de control ni bytes inválidos."""
    return "".join(c if c.isprintable() else "?" for c in s)


def ancho(s):
    n = 0
    for c in s:
        if unicodedata.combining(c):
            continue
        n += 2 if unicodedata.east_asian_width(c) in "WF" else 1
    return n


def recortar(s, w):
    if ancho(s) <= w:
        return s
    out, n = "", 0
    for c in s:
        a = ancho(c)
        if n + a > w - 1:
            break
        out += c
        n += a
    return out + "…" if w > 0 else ""


def recortar_izq(s, w):
    if ancho(s) <= w:
        return s
    while s and ancho(s) > w - 1:
        s = s[1:]
    return "…" + s


def partir(s, w):
    """Divide en líneas que caben en w columnas, sin perder nada."""
    lineas = [""]
    for c in s:
        if ancho(lineas[-1] + c) > w:
            lineas.append("")
        lineas[-1] += c
    return lineas


def es_paquete(real):
    return real.lower().endswith(PELIGROSOS) or any(
        os.path.lexists(os.path.join(real, "Contents", x)) for x in ("Info.plist", "MacOS"))


def examinar(ruta):
    """Mira a dónde lleva la ruta antes de abrirla: (estado, ruta real, motivo, huella).
    Estado: "ok", "avisa" (puede ejecutar algo) o "no" (no se debe abrir)."""
    try:
        real = os.path.realpath(ruta, strict=True)
        s = os.lstat(real)
    except PermissionError:
        return "no", ruta, "Sin permiso: no lo abrí.", None
    except OSError:
        return "no", ruta, "Enlace roto: no lo abrí." if os.path.islink(ruta) else "Ya no existe.", None
    h = (s.st_dev, s.st_ino, s.st_mode, s.st_size, s.st_mtime_ns, s.st_ctime_ns)
    if stat.S_ISDIR(s.st_mode):
        return ("avisa", real, "Es una app o un paquete.", h) if es_paquete(real) else ("ok", real, "", h)
    if not stat.S_ISREG(s.st_mode):
        return "no", real, "Archivo especial: no lo abrí.", h
    motivo = ""
    if s.st_flags & 0x40000000:  # SF_DATALESS: leerlo lo descargaría
        motivo = "Está en la nube, sin comprobar."
    else:
        try:
            fd = os.open(real, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
            try:
                f = os.fstat(fd)
                if (f.st_dev, f.st_ino) != h[:2] or not stat.S_ISREG(f.st_mode):
                    return "no", real, "Ha cambiado: no lo abrí.", h
                inicio = os.read(fd, 16)
            finally:
                os.close(fd)
        except OSError:
            return "no", real, "No se puede leer: no lo abrí.", h
        motivo = next((m for b, m in CABECERAS.items() if inicio.startswith(b)), "")
    if real.lower().endswith(PELIGROSOS) or ruta.lower().endswith(PELIGROSOS):
        motivo = motivo or "Este tipo puede ejecutar algo."
    elif s.st_mode & 0o111:
        motivo = motivo or "Tiene permiso de ejecución."
    return "avisa" if motivo else "ok", real, motivo, h


def citar(ruta):
    """Escapa para la shell. Con caracteres raros usa $'...' en vez de enviarlos."""
    if ruta.startswith(CASA + "/"):
        return "~/" + citar(ruta[len(CASA) + 1:])
    if all(c.isprintable() for c in ruta):
        return shlex.quote(ruta)
    out = ""
    for b in os.fsencode(ruta):
        if chr(b).isalnum() and b < 128 or b in b"/._- ,+=@%:~":
            out += chr(b)
        else:
            out += "\\x%02x" % b
    return "$'" + out + "'"


# ---------- shell de la derecha ----------
class Derecha:
    def __init__(self):
        self.id = None
        self.libre = False
        self.programa = ""
        self.ruta = None
        self.solo = False

    def mirar(self):
        fmt = "#{pane_id}\t#{@libre}\t#{pane_last}\t#{pane_current_command}\t#{pane_current_path}"
        c, out, _ = correr(["tmux", "list-panes", "-t", YO, "-F", fmt], 5)
        self.id, self.solo = None, False
        if c != 0:
            return False
        otras = [p for p in (l.split("\t", 4) for l in out.split("\n")) if len(p) == 5 and p[0] != YO]
        self.solo = not otras
        if not otras:
            return False
        p = next((x for x in otras if x[2] == "1"), otras[0])
        self.id, self.programa, self.ruta = p[0], p[3], p[4]
        self.libre = p[1] == "1" and p[3].lstrip("-") == "zsh"
        return True

    def pwsh_libre(self):
        """True si la línea del cursor es el indicador «PS ruta>» sin nada escrito."""
        c, y, _ = correr(["tmux", "display-message", "-p", "-t", self.id, "#{cursor_y}"], 5)
        if c or not y.strip().isdigit():
            return False
        y = int(y)
        c, out, _ = correr(["tmux", "capture-pane", "-p", "-J", "-t", self.id, "-S", str(max(0, y - 5)),
                            "-E", str(y)], 5)
        return c == 0 and re.match(r"PS [^>]*>\s*$", out.rstrip("\n").split("\n")[-1]) is not None

    def escribir_ps(self, orden, quedarse=False):
        """Escribe una orden de PowerShell sin ejecutarla: directa en pwsh, envuelta en zsh.
        `orden` solo lleva nombres ya validados con NOMBRE_PS (sin comillas)."""
        if self.mirar() and self.programa == "pwsh":
            if not self.pwsh_libre():
                return "pwsh está ocupado o a medias."
            c, _, e = correr(["tmux", "send-keys", "-t", self.id, "-l", "--", orden], 5)
            if c:
                return "tmux falló: " + limpio(e.strip())[:60]
            correr(["tmux", "select-pane", "-t", self.id], 5)
            return None
        return self.escribir("pwsh -NoProfile %s-Command '%s'" % ("-NoLogo -NoExit " if quedarse else "", orden))

    def escribir(self, texto, intro=False):
        """Devuelve None si fue bien, o un aviso."""
        if any(not c.isprintable() for c in texto):
            return "Tiene caracteres de control."
        if not self.mirar():
            return "No encuentro la otra shell."
        if not self.libre:
            if self.programa.lstrip("-") == "zsh":
                return "La derecha está ocupada."
            return "Derecha ocupada con: " + limpio(self.programa)
        # tmux toma un ';' final como separador de órdenes
        arg = texto[:-1] + "\\;" if texto.endswith(";") else texto
        orden = ["tmux", "send-keys", "-t", self.id, "-l", "--", APARTAR]
        c, _, e = correr(orden, 5)
        if c == 0:
            c, _, e = correr(["tmux", "send-keys", "-t", self.id, "-l", "--", arg], 5)
        if c == 0 and intro:
            c, _, e = correr(["tmux", "send-keys", "-t", self.id, "Enter"], 5)
        if c != 0:
            return "tmux falló: " + limpio(e.strip())[:60]
        if not intro:
            correr(["tmux", "select-pane", "-t", self.id], 5)
        return None


# ---------- comandos guardados ----------
def leer_comandos():
    try:
        with open(COMANDOS, encoding="utf-8") as f:
            datos = json.load(f)
        return [{"nombre": str(x["nombre"]), "comando": str(x["comando"])} for x in datos], None
    except FileNotFoundError:
        return [], None
    except (ValueError, KeyError, TypeError, OSError):
        return [], "comandos.json no se puede leer"


def guardar_comandos(lista):
    os.makedirs(DIR, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=DIR, prefix=".comandos-")  # permisos 600
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(lista, f, ensure_ascii=False, indent=2)
        os.replace(tmp, COMANDOS)
    except BaseException:
        if os.path.exists(tmp):
            os.unlink(tmp)
        raise


def ultimo_del_historial():
    try:
        with open(HISTORIAL, "rb") as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 65536))
            crudo = f.read()
    except OSError:
        return None
    b, i = bytearray(), 0  # zsh guarda algunos bytes como 0x83 + (byte ^ 32)
    while i < len(crudo):
        if crudo[i] == 0x83 and i + 1 < len(crudo):
            i += 1
            b.append(crudo[i] ^ 32)
        else:
            b.append(crudo[i])
        i += 1
    lineas = b.decode("utf-8", "replace").rstrip("\n").split("\n")
    entradas, actual = [], ""
    for l in lineas:
        if l.endswith("\\"):
            actual += l[:-1] + " "
            continue
        entradas.append(actual + l)
        actual = ""
    for e in reversed(entradas):
        e = re.sub(r"^: \d+:\d+;", "", e).strip()
        if e and e.split()[0] not in ("panel", "exit"):
            return e
    return None


# ---------- módulos ----------
def cargar_modulos():
    env = dict(os.environ, HOMEBREW_NO_AUTO_UPDATE="1", HOMEBREW_NO_ANALYTICS="1", NO_UPDATE_NOTIFIER="1")
    grupos = []

    def brew(tipo):
        c, out, e = correr(["brew", "list", tipo, "--versions"], 60, env=env)
        if c:
            return [], limpio(e.strip().split("\n")[-1])
        return [(l.split(" ", 1) + [""])[:2] for l in out.split("\n") if l.strip()], None

    def npm():
        _, out, e = correr(["npm", "ls", "-g", "--depth=0", "--json"], 60, env=env)
        try:
            return [[k, str(v.get("version", ""))] for k, v in json.loads(out).get("dependencies", {}).items()], None
        except ValueError:
            return [], limpio(e.strip().split("\n")[-1]) or "sin respuesta"

    def pip():
        _, out, e = correr(["pip3", "list", "--format=json", "--disable-pip-version-check"], 60, env=env)
        try:
            return [[x["name"], x["version"]] for x in json.loads(out)], None
        except ValueError:
            return [], limpio(e.strip().split("\n")[-1]) or "sin respuesta"

    for titulo, f in (("Homebrew: fórmulas", lambda: brew("--formula")), ("Homebrew: apps", lambda: brew("--cask")),
                      ("npm global", npm), ("pip (pip3)", pip)):
        try:
            items, err = f()
        except Exception as e:  # un gestor roto no debe tumbar el panel
            items, err = [], limpio(str(e))
        grupos.append((titulo, sorted(items, key=lambda x: x[0].lower()), err))
    return grupos


# ---------- Microsoft ----------
# Todo sale del disco: no arranca pwsh ni las herramientas, no usa la red y no abre ~/.azure.
NOMBRE_PS = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*\Z")
FAMILIAS = [  # (título, patrón del nombre)
    ("Graph", r"Microsoft\.Graph(\..+)?"),
    ("Azure (Az)", r"Az(\..+)?|AzureRM(\..+)?"),
    ("Exchange", r"ExchangeOnlineManagement"),
    ("Teams", r"MicrosoftTeams"),
    ("SharePoint/PnP", r"PnP\..+|SharePointPnP.*|Microsoft\.Online\.SharePoint\..+"),
    ("Entra", r"Microsoft\.Entra(\..+)?|AzureAD(Preview)?|MSOnline"),
    ("Power Platform", r"Microsoft\.PowerApps(\..+)?|Microsoft\.Xrm\..+"),
    ("Otros de Microsoft", None),
    ("De otros autores", None),
]
CONJUNTOS = ("Az", "Microsoft.Graph", "Microsoft.Graph.Beta", "Microsoft.Entra", "Microsoft.Entra.Beta")
HERRAMIENTAS = ("pwsh", "az", "bicep", "m365", "azd", "dotnet")


def clave_version(v):
    base, _, pre = v.partition("-")
    return [int(x) for x in re.findall(r"[0-9]+", base)], not pre, pre


def leer_trozo(ruta, n=262144):
    """Texto de un archivo normal, sin interpretarlo. Vacío si no se puede leer."""
    try:
        if not os.path.isfile(ruta):  # nada de tuberías ni dispositivos
            return ""
        with open(ruta, "rb") as f:
            b = f.read(n)
    except OSError:
        return ""
    return b.decode("utf-16" if b[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig", "replace")


def dato_psd1(texto, campo):
    m = re.search(r"(?im)^[ \t]*['\"]?%s['\"]?[ \t]*=[ \t]*(['\"])(.*?)\1" % campo, texto)
    return m.group(2).strip() if m else ""


def rutas_modulos(pwsh):
    """Carpetas de PSModulePath en macOS: usuario, todos los usuarios y las de pwsh."""
    datos = os.environ.get("XDG_DATA_HOME") or os.path.join(CASA, ".local", "share")
    r = [os.path.join(datos, "powershell", "Modules"), "/usr/local/share/powershell/Modules"]
    if pwsh:
        r.append(os.path.join(os.path.dirname(os.path.realpath(pwsh)), "Modules"))
    r += [p for p in os.environ.get("PSModulePath", "").split(":") if os.path.isabs(p)]
    vistas = {}
    for p in r:
        vistas.setdefault(os.path.realpath(p), p)
    return list(vistas.values())


def rutas_ordenes():
    """PATH y los sitios donde suelen instalarse, por si el PATH de este panel es anterior."""
    r = [p for p in os.environ.get("PATH", "").split(":") if os.path.isabs(p)]
    r += ["/usr/local/bin", "/opt/homebrew/bin", "/usr/local/share/dotnet", os.path.join(CASA, ".dotnet", "tools")]
    return list(dict.fromkeys(p.rstrip("/") or "/" for p in r))


def huella(ruta):
    try:
        s = os.stat(ruta)
        return s.st_ino, s.st_mtime_ns, s.st_size
    except OSError:
        return None


def leer_modulo(carpeta, nombre):
    """(versiones, autores, rutas de las que depende, rutas a medio instalar). Sin versiones no es un módulo."""
    base = nombre.lower()

    def archivos(dir_):
        try:
            ent = os.listdir(dir_)
        except OSError:
            return [], None, False
        man = next((os.path.join(dir_, n) for n in ent if n.lower() == base + ".psd1"), None)
        return ent, man, bool(man) or any(n.lower() in (base + ".psm1", base + ".dll") for n in ent)

    ent, man, vale = archivos(carpeta)
    deps, medias, buenas = [carpeta], [], []
    for v in ent:
        dir_ = os.path.join(carpeta, v)
        if re.fullmatch(r"[0-9]+(\.[0-9]+){1,3}", v) and os.path.isdir(dir_):
            _, m, ok = archivos(dir_)
            deps.append(dir_)
            if ok:
                buenas.append((v, m))
            if not m:
                medias.append(dir_)
    buenas.sort(key=lambda x: clave_version(x[0]), reverse=True)
    if buenas:
        man = buenas[0][1]
    texto = leer_trozo(man) if man else ""
    if man:
        deps.append(man)
        if not dato_psd1(texto, "ModuleVersion"):
            medias.append(man)
    vers = [v for v, _ in buenas]
    if vers:
        pre = dato_psd1(texto, "Prerelease").lstrip("-")
        if pre:
            vers[0] += "-" + pre
    elif vale:
        vers = [dato_psd1(texto, "ModuleVersion") or "¿?"]
    return vers, (dato_psd1(texto, "CompanyName"), dato_psd1(texto, "Author")), deps, medias


def version_herramienta(orden, ruta):
    real = os.path.realpath(ruta)
    dir_ = os.path.dirname(real)
    if orden == "pwsh":
        m = re.search(r'"Microsoft\.PowerShell\.SDK": "([^"]+)"', leer_trozo(os.path.join(dir_, "pwsh.deps.json"), 65536))
        if m:
            return m.group(1)
    elif orden == "dotnet":
        try:
            vs = [v for v in os.listdir(os.path.join(dir_, "sdk")) if v[:1].isdigit()]
        except OSError:
            vs = []
        return max(vs, key=clave_version) if vs else "sin SDK"
    elif orden == "m365":
        while len(dir_) > 1:
            m = re.search(r'"version":\s*"([^"]+)"', leer_trozo(os.path.join(dir_, "package.json")))
            if m:
                return m.group(1)
            dir_ = os.path.dirname(dir_)
    m = re.search(r"/(?:Cellar|Caskroom)/[^/]+/([^/]+)/", real)
    return m.group(1) if m else "instalado"


def leer_microsoft(cache):
    """{'herr': [(orden, versión)], 'fam': {título: [módulo]}, 'vigilar': rutas cuyos cambios importan}.
    `cache` guarda cada módulo con la huella de sus carpetas: solo se relee lo que cambió."""
    buscar = rutas_ordenes()
    vigilar, herr, mods, vistos = set(buscar), [], {}, set()
    pwsh = None
    for orden in HERRAMIENTAS:
        ruta = shutil.which(orden, path=":".join(buscar))
        if ruta:
            herr.append((orden, version_herramienta(orden, ruta)))
            dir_ = os.path.dirname(os.path.realpath(ruta))
            vigilar |= {dir_, os.path.join(dir_, "sdk")} if orden == "dotnet" else {dir_}
            pwsh = pwsh or (ruta if orden == "pwsh" else None)
    for base in rutas_modulos(pwsh):
        vigilar.add(base)
        try:
            nombres = [n for n in os.listdir(base) if n[0] != "." and os.path.isdir(os.path.join(base, n))]
        except OSError:
            continue
        for n in nombres:
            carpeta = os.path.join(base, n)
            vistos.add(carpeta)
            previo = cache.get(carpeta)
            if not previo or any(huella(r) != h for r, h in previo[0]):
                antes = huella(carpeta)
                datos = leer_modulo(carpeta, n)
                previo = cache[carpeta] = ([(carpeta, antes)] + [(r, huella(r)) for r in datos[2][1:]], datos)
            vers, autores, _, medias = previo[1]
            vigilar.add(carpeta)
            vigilar.update(medias)
            if vers:
                m = mods.setdefault(n.lower(), {"nombre": n, "vers": [], "autores": autores})
                m["vers"] = sorted(set(m["vers"] + vers), key=clave_version, reverse=True)
    for r in set(cache) - vistos:
        del cache[r]
    fam = {t: [] for t, _ in FAMILIAS}
    for m in mods.values():
        for t, patron in FAMILIAS:
            if patron and re.fullmatch(patron, m["nombre"], re.I):
                break
        else:
            de_ms = m["nombre"].lower().startswith("microsoft.") or any(re.match(r"microsoft\b", a, re.I) for a in m["autores"])
            t = "Otros de Microsoft" if de_ms else "De otros autores"
        fam[t].append(m)
    for l in fam.values():
        l.sort(key=lambda m: (m["nombre"] not in CONJUNTOS, m["nombre"].lower()))
    return {"herr": herr, "fam": fam, "vigilar": vigilar}


class Vigia:
    """Avisos del sistema (kqueue) sobre carpetas. Sin sondeos: no gasta CPU mientras nada cambie."""
    NOTAS = select.KQ_NOTE_WRITE | select.KQ_NOTE_EXTEND | select.KQ_NOTE_DELETE | select.KQ_NOTE_RENAME

    def __init__(self):
        self.kq = select.kqueue()
        self.fds = {}
        # también despierta al cambiar el tamaño de la ventana
        self.kq.control([select.kevent(signal.SIGWINCH, select.KQ_FILTER_SIGNAL, select.KQ_EV_ADD)], 0)
        try:  # cada carpeta vigilada usa un descriptor y Terminal da 256
            blando, duro = resource.getrlimit(resource.RLIMIT_NOFILE)
            if blando < 4096:
                resource.setrlimit(resource.RLIMIT_NOFILE, (4096 if duro < 0 else min(4096, duro), duro))
        except (ValueError, OSError):
            pass

    def poner(self, rutas):
        """Vigila justo esas rutas (o su carpeta superior si aún no existen). True si hay alguna nueva."""
        quiero = set()
        for r in rutas:
            while not os.path.exists(r) and r != "/":
                r = os.path.dirname(r)
            quiero.add(r)
        for r in set(self.fds) - quiero:
            os.close(self.fds.pop(r))
        nuevas = False
        for r in quiero - set(self.fds):
            try:
                fd = os.open(r, os.O_EVTONLY | os.O_NONBLOCK)
            except OSError:
                continue
            try:
                self.kq.control([select.kevent(fd, select.KQ_FILTER_VNODE, select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                                               self.NOTAS)], 0)
            except OSError:
                os.close(fd)
                continue
            self.fds[r] = fd
            nuevas = True
        return nuevas

    def leer(self):
        """True si cambió algo vigilado."""
        cambio, ido = False, set()
        for e in self.kq.control(None, 256, 0):
            if e.filter == select.KQ_FILTER_VNODE:
                cambio = True
                if e.fflags & (select.KQ_NOTE_DELETE | select.KQ_NOTE_RENAME):
                    ido.add(e.ident)
        for r in [r for r, fd in self.fds.items() if fd in ido]:
            os.close(self.fds.pop(r))
        return cambio

    def cerrar(self):
        for fd in self.fds.values():
            os.close(fd)
        self.kq.close()


# ---------- git ----------
def leer_git(ruta):
    env = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
    base = ["git", "-c", "core.fsmonitor=false", "-C", ruta]
    c, out, e = correr(base + ["status", "--porcelain=v1", "-b", "-z"], 15, env=env)
    if c:
        falta = "not a git repository" in e or c == 127
        return None, [], "Esta carpeta no usa git." if falta else limpio(e.strip())[:80]
    partes = out.split("\0")
    rama = partes[0][3:] if partes and partes[0].startswith("## ") else "?"
    rama = re.sub(r"^No commits yet on (.*)", r"\1 (sin commits)", rama)
    _, raiz, _ = correr(base + ["rev-parse", "--show-toplevel"], 5, env=env)
    cambios, i = [], 1
    while i < len(partes):
        p = partes[i]
        i += 1
        if len(p) < 4:
            continue
        cambios.append((p[:2], p[3:], os.path.join(raiz.rstrip("\n"), p[3:])))
        if p[0] in "RC":
            i += 1  # nombre anterior
    return rama, cambios, None


# ---------- sistema ----------
def estado_sistema():
    gb = 1000 ** 3
    d = shutil.disk_usage(CASA)
    lineas = ["Disco: %.0f GB libres de %.0f" % (d.free / gb, d.total / gb)]
    _, out, _ = correr(["pmset", "-g", "batt"], 5)
    m = re.search(r"(\d+)%; ([^;]+);", out)
    if m:
        estados = {"charging": "cargando", "discharging": "en uso", "charged": "cargada",
                   "AC attached": "enchufada", "finishing charge": "terminando"}
        lineas.append("Batería: %s %%, %s" % (m.group(1), estados.get(m.group(2).strip(), m.group(2).strip())))
    else:
        lineas.append("Batería: sin datos")
    _, out, _ = correr(["memory_pressure", "-Q"], 5)
    m = re.search(r"free percentage: (\d+)%", out)
    lineas.append("Memoria: %s %% disponible" % m.group(1) if m else "Memoria: sin datos")
    return lineas


ACCESOS = [
    ("Abrir Claude Code", "claude"),
    ("Fondo: Espacio", "fondo:espacio"),
    ("Fondo: países", "fondo:paises"),
    ("Fondo: ciudades", "fondo:ciudades"),
    ("Fondo: universo", "fondo:universo"),
    ("Fondo: negro liso", "fondo:negro"),
    ("Abrir la carpeta en Finder", "finder"),
    ("Disco, batería y memoria", "sistema"),
]


# ---------- interfaz ----------
class Panel:
    def __init__(self, scr):
        self.scr = scr
        self.der = Derecha()
        self.sec = 0
        self.sel = [0] * 6
        self.tope = [0] * 6
        self.aviso = ""
        self.filtro = {1: "", 2: "", 5: ""}
        self.ms = None
        self.ms_cache = {}
        self.vigia = None
        self.pendiente = None
        self.abiertas = set()
        self.ocultos = False
        self.modulos = None
        self.cargando = None
        self.git = (None, [], None)
        self.filas = []
        self.info = []
        self.zonas = []
        self.ancho_ventana = None
        self.mi_ancho = self.puesto = ANCHO
        self.der.mirar()
        self.ruta = self.der.ruta or os.getcwd()
        curses.set_escdelay(25)
        curses.curs_set(0)
        try:
            curses.start_color()
            curses.use_default_colors()
            for i, c in enumerate((curses.COLOR_BLUE, curses.COLOR_CYAN, curses.COLOR_YELLOW, curses.COLOR_RED,
                                   curses.COLOR_GREEN), 1):
                curses.init_pair(i, c, -1)
            self.col = [curses.color_pair(i) for i in range(6)]
        except curses.error:
            self.col = [0] * 6
        self.b5 = getattr(curses, "BUTTON5_PRESSED", 0x200000)
        curses.mousemask(curses.BUTTON1_PRESSED | curses.BUTTON1_CLICKED | curses.BUTTON1_DOUBLE_CLICKED
                         | curses.BUTTON4_PRESSED | self.b5)
        curses.mouseinterval(0)
        self.entrar(0)

    # --- datos ---
    def entrar(self, s):
        self.sec = s
        self.info = []
        if s != 5 and self.vigia:
            self.vigia.cerrar()
            self.vigia = None
        if s == 0:
            self.cargar_carpeta()
        elif s == 1:
            self.cargar_cmds()
        elif s == 2:
            if self.modulos is None and not self.cargando:
                self.pedir_modulos()
            self.filas_modulos()
        elif s == 3:
            self.cargar_git()
        elif s == 5:
            self.cargar_microsoft()
        else:
            self.filas = [(t, None, 0, k) for t, k in ACCESOS]

    def seguir_derecha(self):
        if self.der.mirar() and self.der.ruta and os.path.isdir(self.der.ruta):
            if self.der.ruta != self.ruta:
                self.sel[0] = self.tope[0] = 0
            self.ruta = self.der.ruta

    def cargar_carpeta(self):
        filas = [("..", None, self.col[1], ("dir", os.path.dirname(self.ruta)))]
        try:
            with os.scandir(self.ruta) as it:
                ent = []
                for e in it:
                    if e.name.startswith(".") and not self.ocultos:
                        continue
                    try:
                        d = e.is_dir()
                    except OSError:
                        d = False
                    ent.append((not d, e.name.lower(), e.name, d))
            for _, _, n, d in sorted(ent):
                filas.append((n + ("/" if d else ""), None, self.col[1] if d else 0,
                              ("dir" if d else "arch", os.path.join(self.ruta, n))))
        except PermissionError:
            self.aviso = "Sin permiso para leerla."
        except OSError as e:
            self.aviso = limpio(e.strerror or "No se puede leer.")
        self.filas = filas

    def cargar_cmds(self):
        self.cmds, err = leer_comandos()
        if err:
            self.aviso = err
        f = self.filtro[1].lower()
        self.filas = [(c["nombre"], c["comando"], 0, i) for i, c in enumerate(self.cmds)
                      if f in (c["nombre"] + " " + c["comando"]).lower()]

    def pedir_modulos(self):
        self.modulos = None

        def tarea():
            self.modulos = cargar_modulos()
        self.cargando = threading.Thread(target=tarea, daemon=True)
        self.cargando.start()

    def filas_modulos(self):
        self.filas = []
        f = self.filtro[2].lower()
        for titulo, items, err in self.modulos or []:
            v = [x for x in items if f in x[0].lower()]
            self.filas.append(("%s (%d)" % (titulo, len(v)), None, self.col[3] | curses.A_BOLD, None))
            if err:
                self.filas.append((" " + err, None, self.col[4], None))
            self.filas += [(" " + n, ver, 0, None) for n, ver in v]

    def cargar_microsoft(self):
        """Relee lo que haya cambiado y conserva la fila elegida."""
        def clave(d):
            return (d[0], d[1]["nombre"] if d[0] == "mod" else d[1:2]) if d else None
        elegida = clave(self.filas[self.sel[5]][3]) if self.ms and self.sel[5] < len(self.filas) else None
        self.pendiente = None
        self.vigia = self.vigia or Vigia()
        for _ in range(3):  # si vigila algo nuevo, repasa: pudo cambiar entre leer y vigilar
            self.ms = leer_microsoft(self.ms_cache)
            if not self.vigia.poner(self.ms["vigilar"]):
                break
        self.filas_microsoft()
        for i, f in enumerate(self.filas):
            if elegida and clave(f[3]) == elegida:
                self.sel[5] = i

    def filas_microsoft(self):
        f, negrita = self.filtro[5].lower(), self.col[3] | curses.A_BOLD
        herr = [h for h in self.ms["herr"] if f in h[0]]
        filas = []
        if not f and "pwsh" in dict(herr):
            filas.append(("Abrir PowerShell", None, self.col[5], ("pwsh",)))
        if herr:
            filas.append(("Herramientas", None, negrita, None))
        filas += [(" " + o, v, 0, ("herr", o)) for o, v in herr]
        for titulo, _ in FAMILIAS:
            mods = self.ms["fam"][titulo]
            v = [m for m in mods if f in m["nombre"].lower()]
            if not v:
                continue
            abierta = bool(f) or titulo in self.abiertas
            cab = mods[0]["vers"][0] if not f and (len(mods) == 1 or mods[0]["nombre"] in CONJUNTOS) else None
            filas.append(("%s %s (%d)" % ("▾" if abierta else "▸", titulo, len(v)), cab, negrita, ("fam", titulo)))
            for m in v if abierta else []:
                n = m["nombre"]
                if titulo == "Graph" and n.lower().startswith("microsoft.graph."):
                    n = n[16:]
                mas = " +%d" % (len(m["vers"]) - 1) if len(m["vers"]) > 1 else ""
                filas.append(("  " + n, m["vers"][0] + mas, 0, ("mod", m)))
        if not f and not any(l for t, l in self.ms["fam"].items() if t != "De otros autores"):
            filas += [(l, None, 0, None) for l in ("Aún no hay módulos de Microsoft;", "aparecerán aquí cuando los", "instales.")]
        self.filas = filas

    def esperar(self):
        """Espera una tecla o un aviso de cambios en las carpetas de módulos."""
        self.scr.timeout(0)
        k = self.tecla()
        while k is None:
            v = self.vigia.kq.fileno()
            listos = select.select([0, v], [], [], 0.4 if self.pendiente else None)[0]
            if v in listos and self.vigia.leer():
                self.pendiente = self.pendiente or time.monotonic()
            if listos:
                self.scr.timeout(50 if 0 in listos else 0)
                k = self.tecla()
                if 0 in listos:
                    break
            # espera a que termine la instalación (0,4 s de calma) o como mucho 3 s
            if self.pendiente and (not listos or time.monotonic() - self.pendiente > 3):
                self.cargar_microsoft()
                self.dibujar()
        return k

    def cargar_git(self):
        self.seguir_derecha()
        rama, cambios, err = self.git = leer_git(self.ruta)
        self.filas = [] if err else [("%s %s" % (x, n), None, self.col[5] if x[0] not in " ?" else self.col[4], p)
                                     for x, n, p in cambios]

    # --- dibujo ---
    def poner(self, y, x, s, a=0):
        h, w = self.scr.getmaxyx()
        if 0 <= y < h and 0 <= x < w - 1:
            try:
                self.scr.addstr(y, x, recortar(limpio(s), w - 1 - x), a)
            except curses.error:
                pass

    def ayuda(self):
        return {
            0: ["↵ entrar  → ver  ← subir", ". ocultos  s ir a la shell"],
            1: ["↵ escribir  a nuevo  e editar", "x borrar  / buscar  h último"],
            2: ["/ buscar  r actualizar", "solo lectura"],
            3: ["↵ escribir ruta  r actualizar", ""],
            4: ["↵ usar", ""],
            5: ["↵ abrir  / buscar", "r actualizar"],
        }[self.sec] + ["1-6 sección  F1 shell  q cerrar"]

    def alto_lista(self):
        return self.scr.getmaxyx()[0] - 3 - 4

    def dibujar(self):
        s = self.scr
        s.erase()
        h, w = s.getmaxyx()
        if h < 10 or w < 18:
            self.poner(0, 0, "Agranda la", curses.A_BOLD)
            self.poner(1, 0, "ventana. q sale")
            s.refresh()
            return
        x, self.zonas = 0, []
        for i, n in enumerate(SECCIONES):
            if i == 5 and w < 34:
                n = "MS"
            t = "%d%s" % (i + 1, n) if w >= 32 else str(i + 1)
            self.poner(0, x, t, curses.A_REVERSE | curses.A_BOLD if i == self.sec else self.col[2])
            self.zonas.append((x, x + ancho(t), i))
            x += ancho(t) + 1
        self.poner(1, 0, TITULOS[self.sec], curses.A_BOLD)
        sub = ""
        if self.sec in (0, 3, 4):
            r = self.ruta
            sub = "~" + r[len(CASA):] if r == CASA or r.startswith(CASA + "/") else r
            sub = recortar_izq(limpio(sub), w - 1)
        elif self.filtro.get(self.sec):
            sub = "Buscando: " + self.filtro[self.sec]
        elif self.sec == 5 and self.filas:  # nombre completo de lo elegido
            d = self.filas[max(0, min(self.sel[5], len(self.filas) - 1))][3]
            sub = recortar_izq(limpio(d[1]["nombre"]), w - 1) if d and d[0] == "mod" else ""
        self.poner(2, 0, sub, self.col[2])
        y0, n = 3, self.alto_lista()
        filas = self.filas
        vacio = None
        if self.sec == 1 and not filas:
            vacio = ["Nada por aquí." if self.filtro[1] else "Aún no hay comandos.", "Pulsa a para guardar uno."]
        elif self.sec == 2 and self.cargando:
            vacio = ["Cargando…"]
        elif self.sec == 5 and not filas:
            vacio = ["Nada por aquí."]
        elif self.sec == 3:
            rama, cambios, err = self.git
            if err:
                vacio = [err]
            else:
                self.poner(3, 0, "Rama: " + rama, self.col[3] | curses.A_BOLD)
                self.poner(4, 0, "%d cambios" % len(cambios) if cambios else "Sin cambios")
                y0, n = 5, n - 2
        self.y0, self.n = y0, max(1, n)
        if vacio:
            for i, l in enumerate(vacio):
                for j in range(0, max(1, len(l)), w - 1):
                    self.poner(y0 + i + j // (w - 1), 0, l[j:j + w - 1])
        else:
            c = self.sel[self.sec] = max(0, min(self.sel[self.sec], len(filas) - 1))
            t = self.tope[self.sec]
            t = max(0, min(max(min(t, c), c - self.n + 1), max(0, len(filas) - self.n)))
            self.tope[self.sec] = t
            for i, (txt, der, a, _) in enumerate(filas[t:t + self.n]):
                marca = i + t == c
                if der and self.sec == 5:  # aquí importa la versión: se recorta el nombre
                    txt = recortar(limpio(txt), max(8, w - 3 - ancho(limpio(der))))
                if marca:
                    a |= curses.A_REVERSE
                    self.poner(y0 + i, 0, " " * (w - 1), a)
                self.poner(y0 + i, 0, txt, a)
                if der:
                    libre = w - 2 - ancho(limpio(txt))
                    if libre > 4:
                        d = recortar(limpio(der), libre - 1)
                        self.poner(y0 + i, w - 1 - ancho(d), d, a if marca else self.col[2])
        for i, l in enumerate(self.info):
            self.poner(y0 + self.n - len(self.info) + i, 0, l, self.col[5])
        self.poner(h - 4, 0, self.aviso, self.col[3] | curses.A_BOLD)
        for i, l in enumerate(self.ayuda()):
            self.poner(h - 3 + i, 0, l, self.col[2])
        s.refresh()

    # --- diálogos ---
    def tecla(self):
        try:
            return self.scr.get_wch()
        except curses.error:
            return None

    def pedir(self, titulo, texto=""):
        """Campo de una línea. Devuelve None si se cancela con Esc."""
        texto, cur = "".join(c for c in texto if c.isprintable()), None
        cur = len(texto)
        curses.curs_set(1)
        try:
            while True:
                self.dibujar()
                h, w = self.scr.getmaxyx()
                for y in range(h - 4, h):
                    self.poner(y, 0, " " * (w - 1))
                self.poner(h - 4, 0, titulo, self.col[3] | curses.A_BOLD)
                ini = 0
                while ancho(texto[ini:cur]) > w - 3:
                    ini += 1
                self.poner(h - 3, 0, texto[ini:])
                self.poner(h - 1, 0, "↵ aceptar  Esc cancelar", self.col[2])
                try:
                    self.scr.move(h - 3, min(w - 1, ancho(texto[ini:cur])))
                except curses.error:
                    pass
                self.scr.refresh()
                k = self.tecla()
                if k in ("\n", "\r", curses.KEY_ENTER):
                    return texto
                if k == "\x1b":
                    return None
                if k in (curses.KEY_BACKSPACE, "\x7f", "\b"):
                    if cur:
                        texto, cur = texto[:cur - 1] + texto[cur:], cur - 1
                elif k == curses.KEY_DC:
                    texto = texto[:cur] + texto[cur + 1:]
                elif k == curses.KEY_LEFT:
                    cur = max(0, cur - 1)
                elif k == curses.KEY_RIGHT:
                    cur = min(len(texto), cur + 1)
                elif k in (curses.KEY_HOME, "\x01"):
                    cur = 0
                elif k in (curses.KEY_END, "\x05"):
                    cur = len(texto)
                elif k == "\x15":
                    texto, cur = "", 0
                elif k == curses.KEY_RESIZE:
                    self.redimension()
                elif k == curses.KEY_MOUSE:
                    try:
                        curses.getmouse()
                    except curses.error:
                        pass
                elif isinstance(k, str) and k.isprintable():
                    texto, cur = texto[:cur] + k + texto[cur:], cur + 1
        finally:
            curses.curs_set(0)

    def elegir(self, titulo, opciones, detalle="", defecto=None):
        """opciones: [(tecla, texto)]. Devuelve la tecla o None. Intro elige `defecto` si lo hay."""
        while True:
            self.dibujar()
            h, w = self.scr.getmaxyx()
            y = h - len(opciones) - 1
            extra = partir(limpio(detalle), max(1, w - 1)) if detalle else []
            cabe = max(2, y - 1)
            if len(extra) > cabe:  # el final es lo que dice qué se abre
                extra = ["…"] + extra[1 - cabe:]
            for i in range(y - len(extra), h):
                self.poner(i, 0, " " * (w - 1))
            self.poner(y - len(extra), 0, titulo, self.col[3] | curses.A_BOLD)
            for i, l in enumerate(extra):
                self.poner(y - len(extra) + 1 + i, 0, l)
            for i, (t, n) in enumerate(opciones):
                self.poner(y + 1 + i, 0, "%s  %s" % (t, n))
            self.scr.refresh()
            k = self.tecla()
            if k == curses.KEY_MOUSE:
                try:
                    _, _, my, _, b = curses.getmouse()
                except curses.error:
                    continue
                if b & (curses.BUTTON1_PRESSED | curses.BUTTON1_CLICKED) and 0 <= my - y - 1 < len(opciones):
                    k = opciones[my - y - 1][0]
            if k == curses.KEY_RESIZE:
                self.redimension()
            elif k in ("\x1b", "q"):
                return None
            elif defecto and k in ("\n", "\r", curses.KEY_ENTER):
                return defecto
            elif isinstance(k, str) and k.lower() in [t for t, _ in opciones]:
                return k.lower()

    # --- acciones ---
    def escribir(self, texto, intro=False, bien=""):
        self.aviso = self.der.escribir(texto, intro) or bien
        return self.aviso == bien

    def abrir_app(self, ruta):
        visto = estado, real, motivo, _ = examinar(ruta)
        if estado == "avisa":
            corta = "~" + real[len(CASA):] if real.startswith(CASA + "/") else real
            if self.elegir(motivo, [("n", "No abrir (Intro)"), ("s", "Abrir igualmente")],
                           "Destino: " + corta, "n") != "s":
                self.aviso = "No se abrió."
                return
        if estado != "no" and examinar(ruta) != visto:
            estado, motivo = "no", "Ha cambiado: no lo abrí."
        if estado == "no":
            self.aviso = motivo
            return
        c, _, e = correr(["open", real], 15)
        self.aviso = "Abierto." if c == 0 else limpio(e.strip())[:80]

    def usar(self):
        if not self.filas:
            return
        dato = self.filas[self.sel[self.sec]][3]
        if self.sec == 0:
            tipo, ruta = dato
            if tipo == "dir":
                if self.escribir("cd " + citar(ruta), True, "La shell está en esta carpeta."):
                    self.ir(ruta)
            else:
                r = self.elegir(os.path.basename(ruta), [("a", "Abrir con su app"), ("r", "Escribir su ruta"),
                                                         ("n", "Cancelar")])
                if r == "a":
                    self.abrir_app(ruta)
                elif r == "r":
                    self.escribir(citar(ruta), False, "Ruta escrita a la derecha.")
        elif self.sec == 1:
            self.escribir(self.cmds[dato]["comando"], False, "Escrito. Pulsa Intro allí.")
        elif self.sec == 3:
            self.escribir(citar(dato), False, "Ruta escrita a la derecha.")
        elif self.sec == 4:
            self.acceso(dato)
        elif self.sec == 5 and dato:
            self.usar_microsoft(dato)

    def usar_microsoft(self, dato):
        tipo, escrito = dato[0], "Escrito. Pulsa Intro allí."
        self.info = []
        if tipo == "fam":
            if not self.filtro[5]:
                self.abiertas ^= {dato[1]}
                self.filas_microsoft()
        elif tipo == "pwsh":
            if self.der.mirar() and self.der.programa == "pwsh":
                self.aviso = "Ya está abierto a la derecha."
            elif self.escribir("pwsh -NoLogo", True, "PowerShell abierto."):
                correr(["tmux", "select-pane", "-t", self.der.id], 5)
        elif tipo == "herr":
            self.escribir(dato[1] + " --help", False, escrito)
        elif "pwsh" not in dict(self.ms["herr"]):
            self.aviso = "Falta PowerShell (pwsh)."
        else:
            self.usar_modulo(dato[1], escrito)

    def usar_modulo(self, m, escrito):
        n = m["nombre"]
        ops = [("v", "Ver versiones")]
        if NOMBRE_PS.match(n):
            ops = [("i", "Importar"), ("c", "Ver sus comandos")] + ops
        k = self.elegir(n, ops + [("n", "Cancelar")])
        if k == "v":
            w = self.scr.getmaxyx()[1] - 1
            self.info = ["Versiones instaladas:"] + textwrap.wrap(", ".join(m["vers"]), w)[:self.n - 1]
        elif k == "i":
            lento = "Escrito. Carga todo: tardará." if n in CONJUNTOS else escrito
            self.aviso = self.der.escribir_ps("Import-Module " + n, True) or lento
        elif k == "c":
            filtro = n + ".*" if n in CONJUNTOS else n  # los conjuntos no traen comandos propios
            self.aviso = self.der.escribir_ps("Get-Command -Module " + filtro) or escrito

    def acceso(self, k):
        self.info = []
        if k == "claude":
            if self.escribir("claude", True, "Claude Code abierto."):
                correr(["tmux", "select-pane", "-t", self.der.id], 5)
        elif k.startswith("fondo:"):
            c, _, e = correr(["zsh", "-c", 'source ~/.zshrc; fondo "$1"', "panel", k[6:]], 20)
            self.aviso = "Fondo cambiado." if c == 0 else limpio(e.strip().split("\n")[-1])[:80] or "No se pudo."
        elif k == "finder":
            self.seguir_derecha()
            real = os.path.realpath(self.ruta)
            if not os.path.isdir(real):
                self.aviso = "Ya no existe."
                return
            # `open` lanzaría una app: los paquetes solo se señalan
            c, _, e = correr(["open", "-R", real] if es_paquete(real) else ["open", real], 15)
            self.aviso = "Abierta en Finder." if c == 0 else limpio(e.strip())[:80]
        elif k == "sistema":
            self.info = estado_sistema()

    def ir(self, ruta):
        antes = self.ruta
        self.ruta = ruta
        self.sel[0] = self.tope[0] = 0
        self.cargar_carpeta()
        for i, f in enumerate(self.filas):
            if f[3][1] == antes and i:
                self.sel[0] = i

    def nuevo_comando(self, comando="", i=None):
        viejo = self.cmds[i] if i is not None else None
        com = self.pedir("Comando:", viejo["comando"] if viejo else comando)
        if not com or not com.strip():
            self.aviso = "Cancelado."
            return
        nom = self.pedir("Nombre:", viejo["nombre"] if viejo else com[:30])
        if nom is None:
            self.aviso = "Cancelado."
            return
        self.cambiar(viejo, {"nombre": nom.strip() or com[:30], "comando": com.strip()})

    def cambiar(self, viejo, nuevo):
        """Relee el archivo antes de guardar: puede haber otro panel abierto."""
        lista, err = leer_comandos()
        if err:
            copia = COMANDOS + datetime.datetime.now().strftime(".ilegible-%Y%m%d-%H%M%S")
            try:
                os.replace(COMANDOS, copia)
            except OSError:
                self.aviso = "No puedo guardar."
                return
        if viejo in lista:
            i = lista.index(viejo)
            lista[i:i + 1] = [nuevo] if nuevo else []
        elif nuevo:
            lista.append(nuevo)
        lista.sort(key=lambda c: c["nombre"].lower())
        try:
            guardar_comandos(lista)
            self.aviso = "Guardado." if nuevo else "Borrado."
        except OSError as e:
            self.aviso = "No se guardó: " + limpio(e.strerror or "")
        self.cargar_cmds()

    def redimension(self):
        """Al cambiar la ventana conserva mi ancho; si me quedo solo, salgo."""
        curses.update_lines_cols()
        c, out, _ = correr(["tmux", "display-message", "-p", "-t", YO, "#{window_width} #{pane_width} #{window_panes}"], 5)
        try:
            v, p, n = map(int, out.split())
        except ValueError:
            return
        if n == 1:
            raise SystemExit
        if v == self.ancho_ventana:
            if p != self.puesto:  # lo has movido tú con el ratón
                self.mi_ancho = self.puesto = p
        else:
            self.ancho_ventana = v
            quiero = min(self.mi_ancho, max(18, v * 2 // 5))
            self.puesto = quiero
            if quiero != p:
                correr(["tmux", "resize-pane", "-t", YO, "-x", str(quiero)], 5)

    def raton(self):
        try:
            _, x, y, _, b = curses.getmouse()
        except curses.error:
            return
        s = self.sec
        if b & curses.BUTTON4_PRESSED:
            self.sel[s] = max(0, self.sel[s] - 3)
        elif b & self.b5:
            self.sel[s] += 3
        elif b & (curses.BUTTON1_PRESSED | curses.BUTTON1_CLICKED | curses.BUTTON1_DOUBLE_CLICKED):
            if y == 0:
                for a, z, i in self.zonas:
                    if a <= x < z:
                        self.entrar(i)
            elif self.filas and self.y0 <= y < self.y0 + self.n:
                i = self.tope[s] + y - self.y0
                if i < len(self.filas):
                    # primer clic selecciona, segundo clic usa
                    if i == self.sel[s] and s != 2:
                        self.usar()
                    else:
                        self.sel[s] = i

    def a_la_shell(self):
        """Pasa a la shell y le entrega lo que se haya tecleado justo después de Esc."""
        if not self.der.mirar():
            return
        correr(["tmux", "select-pane", "-t", self.der.id], 5)
        texto = ""
        self.scr.timeout(40)
        while True:
            k = self.tecla()
            if not (isinstance(k, str) and k.isprintable()):
                break
            texto += k
        self.scr.timeout(-1)
        if texto and self.der.libre:
            arg = texto[:-1] + "\\;" if texto.endswith(";") else texto
            correr(["tmux", "send-keys", "-t", self.der.id, "-l", "--", arg], 5)

    def bucle(self):
        self.redimension()
        while True:
            self.dibujar()
            self.scr.timeout(200 if self.cargando else -1)
            k = self.esperar() if self.sec == 5 and not self.cargando else self.tecla()
            if self.cargando and not self.cargando.is_alive():
                self.cargando = None
                if self.sec == 2:
                    self.filas_modulos()
            if k is None:
                continue
            s = self.sec
            if k == curses.KEY_RESIZE:
                self.redimension()
                continue
            self.scr.timeout(-1)
            self.aviso = ""
            if s == 5:
                self.info = []
            if k == curses.KEY_MOUSE:
                self.raton()
            elif k == "q":
                return
            elif isinstance(k, str) and k in "123456" and k:
                self.entrar(int(k) - 1)
            elif k == "\x1b":
                self.a_la_shell()
            elif k == "\t":
                self.entrar((s + 1) % 6)
            elif k == curses.KEY_BTAB:
                self.entrar((s - 1) % 6)
            elif k in (curses.KEY_UP, "k"):
                self.sel[s] = max(0, self.sel[s] - 1)
            elif k in (curses.KEY_DOWN, "j"):
                self.sel[s] += 1
            elif k == curses.KEY_PPAGE:
                self.sel[s] = max(0, self.sel[s] - self.n)
            elif k == curses.KEY_NPAGE:
                self.sel[s] += self.n
            elif k == curses.KEY_HOME:
                self.sel[s] = 0
            elif k == curses.KEY_END:
                self.sel[s] = len(self.filas) - 1
            elif k in ("\n", "\r", curses.KEY_ENTER):
                self.sel[s] = max(0, min(self.sel[s], len(self.filas) - 1))
                self.usar()
            elif k == "r":
                if s == 2 and not self.cargando:
                    self.pedir_modulos()
                    self.filas_modulos()
                else:
                    if s == 5:
                        self.ms_cache.clear()
                    self.entrar(s)
            elif s == 0:
                self.teclas_carpetas(k)
            elif s == 1:
                self.teclas_comandos(k)
            if self.sec in (1, 2, 5) and k == "/":
                f = self.pedir("Buscar (vacío = todo):", self.filtro[self.sec])
                if f is not None:
                    self.filtro[self.sec] = f.strip()
                    self.sel[self.sec] = 0
                    self.entrar(self.sec)

    def teclas_carpetas(self, k):
        self.sel[0] = max(0, min(self.sel[0], len(self.filas) - 1))
        if k in (curses.KEY_LEFT, curses.KEY_BACKSPACE, "\x7f"):
            self.ir(os.path.dirname(self.ruta))
        elif k == curses.KEY_RIGHT:
            tipo, ruta = self.filas[self.sel[0]][3]
            if tipo == "dir":
                self.ir(ruta)
        elif k == ".":
            self.ocultos = not self.ocultos
            self.cargar_carpeta()
        elif k == "s":
            self.seguir_derecha()
            self.cargar_carpeta()

    def teclas_comandos(self, k):
        if k == "a":
            self.nuevo_comando()
        elif k == "h":
            u = ultimo_del_historial()
            if u:
                self.nuevo_comando(u)
            else:
                self.aviso = "El historial está vacío."
        elif k in ("e", "x") and self.filas:
            i = self.filas[max(0, min(self.sel[1], len(self.filas) - 1))][3]
            if k == "e":
                self.nuevo_comando(i=i)
            elif self.elegir("¿Borrar «%s»?" % self.cmds[i]["nombre"], [("s", "Borrar"), ("n", "Cancelar")]) == "s":
                self.cambiar(self.cmds[i], None)


def main():
    if not os.environ.get("TMUX") or not YO:
        sys.exit("Abre el panel con el comando: panel")
    locale.setlocale(locale.LC_ALL, "")
    correr(["tmux", "set-option", "-p", "-t", YO, "@panel", "1"], 5)
    try:
        curses.wrapper(lambda scr: Panel(scr).bucle())
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
