//! PowerShell, sus módulos y herramientas de Microsoft.
//! Todo sale del disco: no arranca pwsh ni las herramientas, no usa la red y no abre ~/.azure.
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const FAMILIAS: [&str; 9] = [
    "Graph",
    "Azure (Az)",
    "Exchange",
    "Teams",
    "SharePoint/PnP",
    "Entra",
    "Power Platform",
    "Otros de Microsoft",
    "De otros autores",
];
pub const DE_OTROS: usize = 8;
const CONJUNTOS: [&str; 5] =
    ["Az", "Microsoft.Graph", "Microsoft.Graph.Beta", "Microsoft.Entra", "Microsoft.Entra.Beta"];
const HERRAMIENTAS: [&str; 6] = ["pwsh", "az", "bicep", "m365", "azd", "dotnet"];

/// Módulos que solo reúnen a otros: no traen comandos propios.
pub fn es_conjunto(n: &str) -> bool {
    CONJUNTOS.contains(&n)
}

/// Nombre que se puede escribir en PowerShell sin comillas.
pub fn nombre_seguro(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_alphanumeric())
        && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn familia(nombre: &str, autores: &[String; 2]) -> usize {
    let n = nombre.to_lowercase();
    let dentro = |base: &str| n.strip_prefix(base).is_some_and(|r| r.len() > 1 && r.starts_with('.'));
    let es = |base: &str| n == base || dentro(base);
    let de_ms = |a: &String| {
        a.to_lowercase()
            .strip_prefix("microsoft")
            .is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    if es("microsoft.graph") {
        0
    } else if es("az") || es("azurerm") {
        1
    } else if n == "exchangeonlinemanagement" {
        2
    } else if n == "microsoftteams" {
        3
    } else if dentro("pnp") || n.starts_with("sharepointpnp") || dentro("microsoft.online.sharepoint") {
        4
    } else if es("microsoft.entra") || ["azuread", "azureadpreview", "msonline"].contains(&n.as_str()) {
        5
    } else if es("microsoft.powerapps") || dentro("microsoft.xrm") {
        6
    } else if n.starts_with("microsoft.") || autores.iter().any(de_ms) {
        7
    } else {
        DE_OTROS
    }
}

/// Orden de versiones: 2.10 va después de 2.9, y una previa antes que la final.
fn clave_version(v: &str) -> (Vec<u64>, bool, String) {
    let (base, previa) = v.split_once('-').unwrap_or((v, ""));
    let numeros = base.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty());
    (numeros.map(|x| x.parse().unwrap_or(u64::MAX)).collect(), previa.is_empty(), previa.into())
}

fn es_version(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    (2..=4).contains(&p.len()) && p.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}

/// Texto de un archivo normal, sin interpretarlo. Vacío si no se puede leer.
fn leer_trozo(ruta: &Path, n: u64) -> String {
    let mut b = Vec::new();
    if ruta.is_file()
        && let Ok(f) = File::open(ruta)
    {
        let _ = f.take(n).read_to_end(&mut b);
    }
    let utf16 = |f: fn([u8; 2]) -> u16| {
        let u: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|p| f(*p)).collect();
        String::from_utf16_lossy(&u)
    };
    match b.get(..2) {
        Some(b"\xff\xfe") => utf16(u16::from_le_bytes),
        Some(b"\xfe\xff") => utf16(u16::from_be_bytes),
        _ => String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).into_owned(),
    }
}

/// Valor de texto de un campo de un manifiesto .psd1, sin ejecutarlo. Salta comentarios y textos.
/// `hondo`: también dentro de otras tablas (Prerelease vive en PrivateData.PSData).
fn dato_psd1(texto: &str, campo: &str, hondo: bool) -> String {
    let c: Vec<char> = texto.chars().collect();
    let (mut i, mut nivel, mut inicio) = (0, 0, true);
    while i < c.len() {
        if inicio
            && (hondo || nivel <= 1)
            && let Some(v) = asignacion(&c[i..], campo)
        {
            return v.trim().to_string();
        }
        match c[i] {
            '\n' | ';' => inicio = true,
            '{' => {
                nivel += 1;
                inicio = true;
            }
            '}' => {
                nivel -= 1;
                inicio = false;
            }
            '#' => {
                let bloque = i > 0 && c[i - 1] == '<';
                while i < c.len() && !(if bloque { c[i] == '>' && c[i - 1] == '#' } else { c[i] == '\n' }) {
                    i += 1;
                }
                inicio = true;
            }
            '\'' | '"' => {
                i += 1 + hasta_comilla(&c[i + 1..], c[i]).1;
                inicio = false;
            }
            x if x.is_whitespace() => {}
            _ => inicio = false,
        }
        i += 1;
    }
    String::new()
}

/// Lee hasta la comilla de cierre (doblada vale por una): el texto y dónde está el cierre.
fn hasta_comilla(c: &[char], q: char) -> (String, usize) {
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] == q {
            if c.get(i + 1) != Some(&q) {
                break;
            }
            i += 1;
        }
        out.push(c[i]);
        i += 1;
    }
    (out, i)
}

/// `Campo = 'valor'` al principio de `c`.
fn asignacion(c: &[char], campo: &str) -> Option<String> {
    let comilla = |x: Option<&char>| matches!(x, Some('\'' | '"'));
    let mut i = usize::from(comilla(c.first()));
    for x in campo.chars() {
        if !c.get(i)?.eq_ignore_ascii_case(&x) {
            return None;
        }
        i += 1;
    }
    i += usize::from(comilla(c.get(i)));
    let blancos = |mut i: usize| {
        while matches!(c.get(i), Some(' ' | '\t')) {
            i += 1;
        }
        i
    };
    i = blancos(i);
    if c.get(i) != Some(&'=') {
        return None;
    }
    i = blancos(i + 1);
    let q = *c.get(i).filter(|_| comilla(c.get(i)))?;
    Some(hasta_comilla(&c[i + 1..], q).0)
}

/// Lo que hay entre `antes` y la siguiente comilla doble.
fn entre_comillas(texto: &str, antes: &str) -> Option<String> {
    let r = texto[texto.find(antes)? + antes.len()..].trim_start().strip_prefix('"')?;
    r.split_once('"').map(|(v, _)| v.to_string()).filter(|v| !v.is_empty())
}

pub type Huella = Option<(u64, i64, i64, u64)>;

fn huella(ruta: &Path) -> Huella {
    fs::metadata(ruta).ok().map(|m| (m.ino(), m.mtime(), m.mtime_nsec(), m.size()))
}

fn nombres(dir: &Path) -> Vec<String> {
    let Ok(it) = fs::read_dir(dir) else { return Vec::new() };
    it.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()
}

#[derive(Default)]
pub struct Leido {
    versiones: Vec<String>,
    autores: [String; 2],
    /// De qué rutas depende lo leído.
    deps: Vec<PathBuf>,
    /// A medio instalar: hay que vigilarlas.
    medias: Vec<PathBuf>,
}

/// Sin versiones no es un módulo.
fn leer_modulo(carpeta: &Path, nombre: &str) -> Leido {
    let base = nombre.to_lowercase();
    let mirar = |dir: &Path| {
        let ent = nombres(dir);
        let hay = |ext: &str| ent.iter().find(|n| n.to_lowercase() == format!("{base}{ext}"));
        let man = hay(".psd1").map(|n| dir.join(n));
        let vale = man.is_some() || hay(".psm1").is_some() || hay(".dll").is_some();
        (man, vale, ent)
    };
    let (mut man, vale, ent) = mirar(carpeta);
    let mut l = Leido { deps: vec![carpeta.into()], ..Default::default() };
    let mut buenas = Vec::new();
    for v in ent.into_iter().filter(|v| es_version(v)) {
        let dir = carpeta.join(&v);
        if dir.is_dir() {
            let (m, ok, _) = mirar(&dir);
            l.deps.push(dir.clone());
            if m.is_none() {
                l.medias.push(dir);
            }
            if ok {
                buenas.push((v, m));
            }
        }
    }
    buenas.sort_by_cached_key(|x| Reverse(clave_version(&x.0)));
    if let Some(primera) = buenas.first() {
        man = primera.1.clone();
    }
    let texto = man.as_deref().map_or(String::new(), |m| leer_trozo(m, 262_144));
    let version = dato_psd1(&texto, "ModuleVersion", false);
    if let Some(m) = man {
        if version.is_empty() {
            l.medias.push(m.clone());
        }
        l.deps.push(m);
    }
    l.versiones = buenas.into_iter().map(|x| x.0).collect();
    if let Some(v) = l.versiones.first_mut() {
        let previa = dato_psd1(&texto, "Prerelease", true);
        let previa = previa.trim_start_matches('-');
        if !previa.is_empty() {
            *v = format!("{v}-{previa}");
        }
    } else if vale {
        l.versiones.push(if version.is_empty() { "¿?".into() } else { version });
    }
    l.autores = ["CompanyName", "Author"].map(|x| dato_psd1(&texto, x, false));
    l
}

fn real(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.into())
}

fn padre(p: &Path) -> PathBuf {
    p.parent().unwrap_or(Path::new("/")).into()
}

fn lista_de_rutas(var: &str) -> Vec<PathBuf> {
    env::split_paths(&env::var_os(var).unwrap_or_default()).filter(|p| p.is_absolute()).collect()
}

/// Carpetas de PSModulePath en macOS: usuario, todos los usuarios y las de pwsh.
fn rutas_modulos(casa: &Path, pwsh: Option<&Path>) -> Vec<PathBuf> {
    let datos = env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty());
    let datos = datos.map_or_else(|| casa.join(".local/share"), PathBuf::from);
    let mut r = vec![datos.join("powershell/Modules"), "/usr/local/share/powershell/Modules".into()];
    r.extend(pwsh.map(|p| padre(&real(p)).join("Modules")));
    r.extend(lista_de_rutas("PSModulePath"));
    let mut vistas = HashSet::new();
    r.retain(|p| vistas.insert(real(p)));
    r
}

/// PATH y los sitios donde suelen instalarse, por si el PATH de este panel es anterior.
fn rutas_ordenes(casa: &Path) -> Vec<PathBuf> {
    let mut r = lista_de_rutas("PATH");
    r.extend(["/usr/local/bin", "/opt/homebrew/bin", "/usr/local/share/dotnet"].map(PathBuf::from));
    r.push(casa.join(".dotnet/tools"));
    let mut vistas = HashSet::new();
    r.retain(|p| vistas.insert(p.clone()));
    r
}

fn buscar_orden(orden: &str, rutas: &[PathBuf]) -> Option<PathBuf> {
    let vale = |p: &PathBuf| fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0);
    rutas.iter().map(|r| r.join(orden)).find(vale)
}

fn version_herramienta(orden: &str, ruta: &Path) -> String {
    let real = real(ruta);
    let dir = padre(&real);
    let v = match orden {
        "pwsh" => entre_comillas(&leer_trozo(&dir.join("pwsh.deps.json"), 65536), "\"Microsoft.PowerShell.SDK\":"),
        "dotnet" => {
            let sdk = nombres(&dir.join("sdk")).into_iter().filter(|v| v.starts_with(|c: char| c.is_ascii_digit()));
            Some(sdk.max_by_key(|v| clave_version(v)).unwrap_or("sin SDK".into()))
        }
        "m365" => dir
            .ancestors()
            .filter(|d| d.parent().is_some())
            .find_map(|d| entre_comillas(&leer_trozo(&d.join("package.json"), 262_144), "\"version\":")),
        _ => None,
    };
    v.or_else(|| de_homebrew(&real)).unwrap_or("instalado".into())
}

/// La versión en `…/Cellar/az/2.80.0/bin/az`.
fn de_homebrew(real: &Path) -> Option<String> {
    let p: Vec<_> = real.iter().map(|x| x.to_string_lossy()).collect();
    let i = p.iter().position(|x| x == "Cellar" || x == "Caskroom")?;
    (i + 3 < p.len()).then(|| p[i + 2].to_string())
}

pub struct Modulo {
    pub nombre: String,
    pub versiones: Vec<String>,
    autores: [String; 2],
}

pub struct Microsoft {
    /// (orden, versión)
    pub herramientas: Vec<(&'static str, String)>,
    /// Una lista por cada una de `FAMILIAS`.
    pub familias: [Vec<Rc<Modulo>>; 9],
    /// Rutas cuyos cambios importan.
    pub vigilar: HashSet<PathBuf>,
}

impl Microsoft {
    pub fn hay(&self, orden: &str) -> bool {
        self.herramientas.iter().any(|h| h.0 == orden)
    }
}

/// Cada módulo con la huella de sus carpetas: solo se relee lo que cambió.
pub type Cache = HashMap<PathBuf, (Vec<(PathBuf, Huella)>, Leido)>;

pub fn leer(casa: &Path, cache: &mut Cache) -> Microsoft {
    let buscar = rutas_ordenes(casa);
    let mut vigilar: HashSet<PathBuf> = buscar.iter().cloned().collect();
    let mut herramientas = Vec::new();
    let mut pwsh = None;
    for orden in HERRAMIENTAS {
        if let Some(ruta) = buscar_orden(orden, &buscar) {
            herramientas.push((orden, version_herramienta(orden, &ruta)));
            let dir = padre(&real(&ruta));
            if orden == "dotnet" {
                vigilar.insert(dir.join("sdk"));
            }
            vigilar.insert(dir);
            if orden == "pwsh" {
                pwsh = Some(ruta);
            }
        }
    }
    let mut mods: BTreeMap<String, Modulo> = BTreeMap::new();
    let mut vistos = HashSet::new();
    for base in rutas_modulos(casa, pwsh.as_deref()) {
        vigilar.insert(base.clone());
        for n in nombres(&base) {
            let carpeta = base.join(&n);
            if n.starts_with('.') || !carpeta.is_dir() {
                continue;
            }
            vistos.insert(carpeta.clone());
            let vale = cache.get(&carpeta).is_some_and(|(h, _)| h.iter().all(|(r, h)| huella(r) == *h));
            if !vale {
                let antes = huella(&carpeta); // antes de leer: un cambio a mitad se nota la próxima vez
                let l = leer_modulo(&carpeta, &n);
                let mut h = vec![(carpeta.clone(), antes)];
                h.extend(l.deps[1..].iter().map(|r| (r.clone(), huella(r))));
                cache.insert(carpeta.clone(), (h, l));
            }
            let l = &cache[&carpeta].1;
            vigilar.insert(carpeta);
            vigilar.extend(l.medias.iter().cloned());
            if !l.versiones.is_empty() {
                let nuevo = || Modulo { nombre: n.clone(), versiones: Vec::new(), autores: l.autores.clone() };
                let m = mods.entry(n.to_lowercase()).or_insert_with(nuevo);
                m.versiones.extend(l.versiones.iter().cloned());
                m.versiones.sort_by_cached_key(|v| Reverse(clave_version(v)));
                m.versiones.dedup();
            }
        }
    }
    cache.retain(|r, _| vistos.contains(r));
    let mut familias: [Vec<Rc<Modulo>>; 9] = Default::default();
    for m in mods.into_values() {
        familias[familia(&m.nombre, &m.autores)].push(Rc::new(m));
    }
    for f in &mut familias {
        f.sort_by_key(|m| (!es_conjunto(&m.nombre), m.nombre.to_lowercase()));
    }
    Microsoft { herramientas, familias, vigilar }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn manifiestos() {
        let t = "# ModuleVersion = '0'\n<# ModuleVersion = '1' #>\n@{\n  Description = 'a; ModuleVersion = ''2'' }'\n  \
                 RequiredModules = @(@{ModuleName='x'; ModuleVersion='3'})\n  \"moduleversion\"\t= \"4.5\"\n  \
                 Author = 'O''Brien'; PrivateData = @{ PSData = @{\n Prerelease = '-beta' } }\n}";
        assert_eq!(dato_psd1(t, "ModuleVersion", false), "4.5");
        assert_eq!(dato_psd1(t, "Author", false), "O'Brien");
        assert_eq!(dato_psd1(t, "Prerelease", false), "");
        assert_eq!(dato_psd1(t, "Prerelease", true), "-beta");
        assert_eq!(dato_psd1("ModuleVersion = $x", "ModuleVersion", false), "");
        for roto in ["", "'", "@{ Author = '", "<#", "#", "}}}", "Author", "Author =", "\"Author"] {
            dato_psd1(roto, "Author", true);
        }
    }

    #[test]
    fn versiones() {
        let mut v = vec!["2.9.0", "2.10.0", "2.10.0-beta", "10.0"];
        v.sort_by_key(|x| clave_version(x));
        assert_eq!(v, ["2.9.0", "2.10.0-beta", "2.10.0", "10.0"]);
        assert!(
            es_version("1.0")
                && es_version("1.2.3.4")
                && !es_version("1")
                && !es_version("1.2.3.4.5")
                && !es_version("1.a")
        );
        assert_eq!(de_homebrew(Path::new("/o/Cellar/az/2.8/bin/az")).as_deref(), Some("2.8"));
        assert_eq!(de_homebrew(Path::new("/o/Cellar/az")), None);
    }

    #[test]
    fn familias_y_nombres() {
        let nadie = [String::new(), String::new()];
        let f = |n: &str| FAMILIAS[familia(n, &nadie)];
        assert_eq!(f("microsoft.graph.Users"), "Graph");
        assert_eq!(f("Azul"), "De otros autores");
        assert_eq!(f("AzureRM.X"), "Azure (Az)");
        assert_eq!(f("PnP.PowerShell"), "SharePoint/PnP");
        assert_eq!(f("AzureADPreview"), "Entra");
        assert_eq!(f("Microsoft.Xrm.Data"), "Power Platform");
        assert_eq!(f("Microsoft.X"), "Otros de Microsoft");
        assert_eq!(familia("X", &["Microsoft Corp".into(), String::new()]), 7);
        assert_eq!(familia("X", &["Microsoftware".into(), String::new()]), DE_OTROS);
        assert!(
            nombre_seguro("Az.Accounts-2_x") && !nombre_seguro("a'b") && !nombre_seguro("-a") && !nombre_seguro("")
        );
    }
}
