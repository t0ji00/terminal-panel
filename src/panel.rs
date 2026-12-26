//! La interfaz: secciones, teclas, ratón y diálogos.
use std::collections::HashSet;
use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::abrir::{Estado, es_paquete, examinar};
use crate::comandos::{self, Comando};
use crate::derecha::{Derecha, Medidas};
use crate::entrada::{Entrada, Suceso, Tecla};
use crate::git::{self, Repo};
use crate::microsoft::{self, DE_OTROS, FAMILIAS, Microsoft, Modulo};
use crate::modulos::{self, Grupo};
use crate::pantalla::{AMARILLO, AZUL, CIAN, Estilo, NORMAL, Pantalla, ROJO, VERDE};
use crate::proceso::correr;
use crate::sistema;
use crate::texto::{
    ancho, citar, con_virgulilla, imprimible, limpio, limpio_os, partir, partir_palabras, primeros, recortar,
    recortar_izq, ultima_linea,
};

const ANCHO: usize = 34;
const PESTANAS: [&str; 6] = ["Carp", "Cmds", "Mód", "Git", "Más", "Micro"];
const TITULOS: [&str; 6] = ["Carpetas", "Comandos", "Módulos", "Git", "Accesos", "Microsoft"];
const CARPETAS: usize = 0;
const COMANDOS: usize = 1;
const MODULOS: usize = 2;
const GIT: usize = 3;
const ACCESOS: usize = 4;
const MICROSOFT: usize = 5;
const ESCRITO: &str = "Escrito. Pulsa Intro allí.";
const TITULO: Estilo = AMARILLO.negrita();
/// Una instalación escribe muchas veces: se espera a que calle, pero no para siempre.
const CALMA: Duration = Duration::from_millis(400);
const TOPE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Acceso {
    Claude,
    Fondo(&'static str),
    Finder,
    Sistema,
}

const LISTA_ACCESOS: [(&str, Acceso); 8] = [
    ("Abrir Claude Code", Acceso::Claude),
    ("Fondo: Espacio", Acceso::Fondo("espacio")),
    ("Fondo: países", Acceso::Fondo("paises")),
    ("Fondo: ciudades", Acceso::Fondo("ciudades")),
    ("Fondo: universo", Acceso::Fondo("universo")),
    ("Fondo: negro liso", Acceso::Fondo("negro")),
    ("Abrir la carpeta en Finder", Acceso::Finder),
    ("Disco, batería y memoria", Acceso::Sistema),
];

/// Qué hay detrás de una fila.
#[derive(Clone)]
enum Dato {
    Nada,
    Carpeta(PathBuf),
    Archivo(PathBuf),
    Comando(Comando),
    Cambio(PathBuf),
    Acceso(Acceso),
    Pwsh,
    Herramienta(&'static str),
    Familia(usize),
    Modulo(Rc<Modulo>),
}

impl Dato {
    /// Para volver a encontrar la misma fila de Microsoft después de releer.
    fn clave(&self) -> Option<(u8, String)> {
        Some(match self {
            Dato::Pwsh => (0, String::new()),
            Dato::Herramienta(h) => (1, h.to_string()),
            Dato::Familia(i) => (2, i.to_string()),
            Dato::Modulo(m) => (3, m.nombre.clone()),
            _ => return None,
        })
    }
}

struct Fila {
    texto: String,
    /// Texto alineado a la derecha.
    der: Option<String>,
    estilo: Estilo,
    dato: Dato,
}

impl Fila {
    fn new(texto: impl Into<String>, estilo: Estilo, dato: Dato) -> Self {
        Fila { texto: texto.into(), der: None, estilo, dato }
    }

    fn con(mut self, der: impl Into<String>) -> Self {
        self.der = Some(der.into()).filter(|d| !d.is_empty());
        self
    }
}

pub struct Panel {
    pantalla: Pantalla,
    entrada: Entrada,
    der: Derecha,
    casa: PathBuf,
    archivo_comandos: PathBuf,
    historial: PathBuf,
    seccion: usize,
    sel: [usize; 6],
    tope: [usize; 6],
    filtro: [String; 6],
    filas: Vec<Fila>,
    /// Líneas sueltas al pie de la lista.
    info: Vec<String>,
    aviso: String,
    /// Dónde está cada pestaña: desde, hasta.
    zonas: Vec<(usize, usize)>,
    /// Primera fila de la lista y cuántas caben.
    y0: usize,
    n: usize,
    ruta: PathBuf,
    ocultos: bool,
    modulos: Vec<Grupo>,
    modulos_pedidos: bool,
    cargando: Option<Receiver<Vec<Grupo>>>,
    git: Result<Repo, String>,
    ms: Option<Microsoft>,
    ms_cache: microsoft::Cache,
    abiertas: HashSet<usize>,
    ventana: usize,
    mi_ancho: usize,
    puesto: usize,
    salir: bool,
}

impl Panel {
    pub fn new(yo: String) -> io::Result<Self> {
        let casa = PathBuf::from(env::var_os("HOME").unwrap_or_else(|| "/".into()));
        let dir = env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let dir = dir.unwrap_or_else(|| casa.join(".config/panel"));
        let mut der = Derecha::new(yo);
        let medidas = der.empezar();
        let entrada = Entrada::new()?;
        let ruta = der.ruta.clone().or_else(|| env::current_dir().ok()).unwrap_or_else(|| casa.clone());
        let mut p = Panel {
            pantalla: Pantalla::new()?,
            entrada,
            der,
            archivo_comandos: dir.join("comandos.json"),
            historial: env::var_os("PANEL_HISTORIAL").map_or_else(|| casa.join(".zsh_history"), PathBuf::from),
            casa,
            seccion: CARPETAS,
            sel: [0; 6],
            tope: [0; 6],
            filtro: Default::default(),
            filas: vec![],
            info: vec![],
            aviso: String::new(),
            zonas: vec![],
            y0: 3,
            n: 1,
            ruta,
            ocultos: false,
            modulos: vec![],
            modulos_pedidos: false,
            cargando: None,
            git: Err(String::new()),
            ms: None,
            ms_cache: Default::default(),
            abiertas: HashSet::new(),
            ventana: 0,
            mi_ancho: ANCHO,
            puesto: ANCHO,
            salir: false,
        };
        p.ajustar(medidas);
        p.entrar(CARPETAS);
        Ok(p)
    }

    // ---------- datos ----------
    fn entrar(&mut self, s: usize) {
        self.seccion = s;
        self.info.clear();
        if s != MICROSOFT {
            self.entrada.vigilar(&HashSet::new());
        }
        match s {
            CARPETAS => self.cargar_carpeta(),
            COMANDOS => self.cargar_comandos(),
            MODULOS => {
                if !self.modulos_pedidos {
                    self.pedir_modulos();
                }
                self.filas_modulos();
            }
            GIT => self.cargar_git(),
            ACCESOS => {
                self.filas = LISTA_ACCESOS.iter().map(|(t, a)| Fila::new(*t, NORMAL, Dato::Acceso(*a))).collect();
            }
            _ => self.cargar_microsoft(),
        }
    }

    fn seguir_derecha(&mut self) {
        if self.der.mirar()
            && let Some(r) = self.der.ruta.clone().filter(|r| r.is_dir())
        {
            if r != self.ruta {
                self.sel[CARPETAS] = 0;
                self.tope[CARPETAS] = 0;
            }
            self.ruta = r;
        }
    }

    fn cargar_carpeta(&mut self) {
        let arriba = self.ruta.parent().unwrap_or(&self.ruta).to_path_buf();
        let mut filas = vec![Fila::new("..", AZUL, Dato::Carpeta(arriba))];
        match std::fs::read_dir(&self.ruta) {
            Ok(it) => {
                let mut ent: Vec<_> = it
                    .flatten()
                    .filter(|e| self.ocultos || !e.file_name().as_encoded_bytes().starts_with(b"."))
                    .map(|e| {
                        let enlace = e.file_type().is_ok_and(|t| t.is_symlink());
                        let dir = if enlace { e.path().is_dir() } else { e.file_type().is_ok_and(|t| t.is_dir()) };
                        let n = e.file_name();
                        (!dir, n.to_string_lossy().to_lowercase(), n)
                    })
                    .collect();
                ent.sort();
                filas.extend(ent.into_iter().map(|(archivo, _, n)| {
                    let (texto, ruta) = (limpio_os(&n), self.ruta.join(&n));
                    if archivo {
                        Fila::new(texto, NORMAL, Dato::Archivo(ruta))
                    } else {
                        Fila::new(texto + "/", AZUL, Dato::Carpeta(ruta))
                    }
                }));
            }
            Err(e) => {
                self.aviso = match e.kind() {
                    io::ErrorKind::PermissionDenied => "Sin permiso para leerla.".into(),
                    io::ErrorKind::NotFound => "Ya no existe.".into(),
                    _ => "No se puede leer.".into(),
                }
            }
        }
        self.filas = filas;
    }

    fn cargar_comandos(&mut self) {
        let lista = comandos::leer(&self.archivo_comandos).unwrap_or_else(|()| {
            self.aviso = "comandos.json no se puede leer".into();
            vec![]
        });
        let f = self.filtro[COMANDOS].to_lowercase();
        self.filas = lista
            .into_iter()
            .filter(|c| format!("{} {}", c.nombre, c.comando).to_lowercase().contains(&f))
            .map(|c| Fila::new(&c.nombre, NORMAL, Dato::Comando(c.clone())).con(&c.comando))
            .collect();
    }

    /// Consulta los gestores en otro hilo; al terminar, avisa por `entrada`.
    fn pedir_modulos(&mut self) {
        self.modulos.clear();
        self.modulos_pedidos = true;
        let (tx, rx) = channel();
        let aviso = self.entrada.aviso();
        self.cargando = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(modulos::cargar());
            aviso.listo();
        });
    }

    fn filas_modulos(&mut self) {
        let f = self.filtro[MODULOS].to_lowercase();
        self.filas.clear();
        for g in &self.modulos {
            let v: Vec<_> = g.items.iter().filter(|x| x.0.to_lowercase().contains(&f)).collect();
            self.filas.push(Fila::new(format!("{} ({})", g.titulo, v.len()), TITULO, Dato::Nada));
            self.filas.extend(g.error.iter().map(|e| Fila::new(format!(" {e}"), ROJO, Dato::Nada)));
            self.filas.extend(v.iter().map(|(n, ver)| Fila::new(format!(" {n}"), NORMAL, Dato::Nada).con(ver)));
        }
    }

    fn cargar_git(&mut self) {
        self.seguir_derecha();
        self.git = git::leer(&self.ruta);
        self.filas.clear();
        if let Ok(r) = &self.git {
            self.filas.extend(r.cambios.iter().map(|c| {
                let preparado = !c.estado.starts_with([' ', '?']);
                let color = if preparado { VERDE } else { ROJO };
                Fila::new(format!("{} {}", c.estado, c.nombre), color, Dato::Cambio(c.ruta.clone()))
            }));
        }
    }

    /// Relee lo que haya cambiado y conserva la fila elegida.
    fn cargar_microsoft(&mut self) {
        let elegida = match &self.ms {
            Some(_) => self.filas.get(self.sel[MICROSOFT]).and_then(|f| f.dato.clave()),
            None => None,
        };
        for _ in 0..3 {
            // si vigila algo nuevo, repasa: pudo cambiar entre leer y vigilar
            let ms = microsoft::leer(&self.casa, &mut self.ms_cache);
            let nuevas = self.entrada.vigilar(&ms.vigilar);
            self.ms = Some(ms);
            if !nuevas {
                break;
            }
        }
        self.filas_microsoft();
        if elegida.is_some()
            && let Some(i) = self.filas.iter().position(|f| f.dato.clave() == elegida)
        {
            self.sel[MICROSOFT] = i;
        }
    }

    fn filas_microsoft(&mut self) {
        let Some(ms) = &self.ms else { return };
        let f = self.filtro[MICROSOFT].to_lowercase();
        let mut filas = vec![];
        if f.is_empty() && ms.hay("pwsh") {
            filas.push(Fila::new("Abrir PowerShell", VERDE, Dato::Pwsh));
        }
        let herr: Vec<_> = ms.herramientas.iter().filter(|h| h.0.contains(&f)).collect();
        if !herr.is_empty() {
            filas.push(Fila::new("Herramientas", TITULO, Dato::Nada));
        }
        filas.extend(herr.iter().map(|(o, v)| Fila::new(format!(" {o}"), NORMAL, Dato::Herramienta(o)).con(v)));
        for (i, mods) in ms.familias.iter().enumerate() {
            let v: Vec<_> = mods.iter().filter(|m| m.nombre.to_lowercase().contains(&f)).collect();
            if v.is_empty() {
                continue;
            }
            let abierta = !f.is_empty() || self.abiertas.contains(&i);
            let flecha = if abierta { "▾" } else { "▸" };
            let mut cab = Fila::new(format!("{flecha} {} ({})", FAMILIAS[i], v.len()), TITULO, Dato::Familia(i));
            if f.is_empty() && (mods.len() == 1 || microsoft::es_conjunto(&mods[0].nombre)) {
                cab = cab.con(&mods[0].versiones[0]);
            }
            filas.push(cab);
            for m in v.into_iter().filter(|_| abierta) {
                let corto = if i == 0 { sin_prefijo(&m.nombre, "microsoft.graph.") } else { &m.nombre };
                let mas = match m.versiones.len() {
                    1 => String::new(),
                    n => format!(" +{}", n - 1),
                };
                let fila = Fila::new(format!("  {corto}"), NORMAL, Dato::Modulo(m.clone()));
                filas.push(fila.con(format!("{}{mas}", m.versiones[0])));
            }
        }
        if f.is_empty() && ms.familias[..DE_OTROS].iter().all(Vec::is_empty) {
            let nota = ["Aún no hay módulos de Microsoft;", "aparecerán aquí cuando los", "instales."];
            filas.extend(nota.map(|l| Fila::new(l, NORMAL, Dato::Nada)));
        }
        self.filas = filas;
    }

    // ---------- dibujo ----------
    fn ayuda(&self) -> [&'static str; 3] {
        let [a, b] = match self.seccion {
            CARPETAS => ["↵ entrar  → ver  ← subir", ". ocultos  s ir a la shell"],
            COMANDOS => ["↵ escribir  a nuevo  e editar", "x borrar  / buscar  h último"],
            MODULOS => ["/ buscar  r actualizar", "solo lectura"],
            GIT => ["↵ escribir ruta  r actualizar", ""],
            ACCESOS => ["↵ usar", ""],
            _ => ["↵ abrir  / buscar", "r actualizar"],
        };
        [a, b, "1-6 sección  F1 shell  q cerrar"]
    }

    fn limitar(&mut self) -> usize {
        let s = self.seccion;
        self.sel[s] = self.sel[s].min(self.filas.len().saturating_sub(1));
        self.sel[s]
    }

    fn dibujar(&mut self) {
        self.componer();
        self.pantalla.mostrar();
    }

    /// Prepara la pantalla sin enviarla, para que un diálogo pueda taparla en parte.
    fn componer(&mut self) {
        self.pantalla.borrar();
        let (h, w, s) = (self.pantalla.alto, self.pantalla.ancho, self.seccion);
        self.zonas.clear();
        if h < 10 || w < 18 {
            self.pantalla.poner(0, 0, "Agranda la", NORMAL.negrita());
            self.pantalla.poner(1, 0, "ventana. q sale", NORMAL);
            return;
        }
        let mut x = 0;
        for (i, n) in PESTANAS.iter().enumerate() {
            let t = match (i, w) {
                (_, ..32) => format!("{}", i + 1),
                (MICROSOFT, ..34) => format!("{}MS", i + 1),
                _ => format!("{}{n}", i + 1),
            };
            self.pantalla.poner(0, x, &t, if i == s { NORMAL.inverso().negrita() } else { CIAN });
            self.zonas.push((x, x + ancho(&t)));
            x += ancho(&t) + 1;
        }
        self.pantalla.poner(1, 0, TITULOS[s], NORMAL.negrita());
        let elegida = self.limitar();
        let sub = match s {
            CARPETAS | GIT | ACCESOS => recortar_izq(&con_virgulilla(&self.ruta, &self.casa), w - 1),
            _ if !self.filtro[s].is_empty() => format!("Buscando: {}", self.filtro[s]),
            _ => match self.filas.get(elegida).map(|f| &f.dato) {
                Some(Dato::Modulo(m)) => recortar_izq(&limpio(&m.nombre), w - 1), // el nombre completo
                _ => String::new(),
            },
        };
        self.pantalla.poner(2, 0, &sub, CIAN);
        (self.y0, self.n) = (3, h - 7);
        let vacio: Vec<String> = match (s, &self.git) {
            (COMANDOS, _) if self.filas.is_empty() => {
                let nada = if self.filtro[s].is_empty() { "Aún no hay comandos." } else { "Nada por aquí." };
                vec![nada.into(), "Pulsa a para guardar uno.".into()]
            }
            (MODULOS, _) if self.cargando.is_some() => vec!["Cargando…".into()],
            (MICROSOFT, _) if self.filas.is_empty() => vec!["Nada por aquí.".into()],
            (GIT, Err(e)) => vec![e.clone()],
            (GIT, Ok(r)) => {
                self.pantalla.poner(3, 0, &format!("Rama: {}", r.rama), TITULO);
                let cuantos = match r.cambios.len() {
                    0 => "Sin cambios".into(),
                    1 => "1 cambio".into(),
                    n => format!("{n} cambios"),
                };
                self.pantalla.poner(4, 0, &cuantos, NORMAL);
                (self.y0, self.n) = (5, (h - 9).max(1));
                vec![]
            }
            _ => vec![],
        };
        if vacio.is_empty() {
            self.dibujar_filas(elegida);
        }
        for (i, l) in vacio.iter().flat_map(|l| partir(l, w - 1)).enumerate() {
            self.pantalla.poner(self.y0 + i, 0, &l, NORMAL);
        }
        let desde = (self.y0 + self.n).saturating_sub(self.info.len());
        for (i, l) in self.info.iter().enumerate() {
            self.pantalla.poner(desde + i, 0, l, VERDE);
        }
        self.pantalla.poner(h - 4, 0, &self.aviso, TITULO);
        for (i, l) in self.ayuda().iter().enumerate() {
            self.pantalla.poner(h - 3 + i, 0, l, CIAN);
        }
    }

    fn dibujar_filas(&mut self, elegida: usize) {
        let (w, s, n) = (self.pantalla.ancho, self.seccion, self.n);
        let t = self.tope[s].min(elegida).max((elegida + 1).saturating_sub(n));
        let t = t.min(self.filas.len().saturating_sub(n));
        self.tope[s] = t;
        for (i, f) in self.filas.iter().enumerate().skip(t).take(n) {
            let y = self.y0 + i - t;
            let marca = i == elegida;
            let estilo = if marca { f.estilo.inverso() } else { f.estilo };
            let mut texto = limpio(&f.texto);
            let der = f.der.as_deref().map(limpio);
            if let Some(d) = der.as_ref().filter(|_| s == MICROSOFT) {
                // aquí importa la versión: se recorta el nombre
                texto = recortar(&texto, (w - 3).saturating_sub(ancho(d)).max(8));
            }
            if marca {
                self.pantalla.poner(y, 0, &" ".repeat(w - 1), estilo);
            }
            self.pantalla.poner(y, 0, &texto, estilo);
            let libre = (w - 2).saturating_sub(ancho(&texto));
            if let Some(d) = der.filter(|_| libre > 4) {
                let d = recortar(&d, libre - 1);
                self.pantalla.poner(y, w - 1 - ancho(&d), &d, if marca { estilo } else { CIAN });
            }
        }
    }

    // ---------- diálogos ----------
    /// La siguiente tecla de un diálogo; atiende los cambios de tamaño. `None`: hay que redibujar o salir.
    fn tecla_dialogo(&mut self) -> Option<Tecla> {
        match self.entrada.tecla(None) {
            Suceso::Tecla(Tecla::Car('\x03')) | Suceso::Adios => self.salir = true,
            Suceso::Tecla(t) => return Some(t),
            Suceso::Tamano => self.redimension(),
            _ => {}
        }
        None
    }

    /// Campo de una línea. `None` si se cancela con Esc.
    fn pedir(&mut self, titulo: &str, texto: &str) -> Option<String> {
        let mut t: Vec<char> = texto.chars().filter(|c| imprimible(*c)).collect();
        let mut cur = t.len();
        while !self.salir {
            self.componer();
            let (h, w) = (self.pantalla.alto, self.pantalla.ancho);
            if h >= 4 && w >= 4 {
                (h - 4..h).for_each(|y| self.pantalla.tapar(y));
                self.pantalla.poner(h - 4, 0, titulo, TITULO);
                let hasta = |ini: usize| t[ini..cur].iter().collect::<String>();
                let ini = (0..=cur).find(|i| ancho(&hasta(*i)) <= w - 3).unwrap_or(cur);
                self.pantalla.poner(h - 3, 0, &t[ini..].iter().collect::<String>(), NORMAL);
                self.pantalla.poner(h - 1, 0, "↵ aceptar  Esc cancelar", CIAN);
                self.pantalla.cursor = Some((h - 3, ancho(&hasta(ini))));
            }
            self.pantalla.mostrar();
            match self.tecla_dialogo() {
                Some(Tecla::Intro) => return Some(t.into_iter().collect()),
                Some(Tecla::Esc) => return None,
                Some(Tecla::Retroceso) if cur > 0 => {
                    cur -= 1;
                    t.remove(cur);
                }
                Some(Tecla::Supr) if cur < t.len() => {
                    t.remove(cur);
                }
                Some(Tecla::Izquierda) => cur = cur.saturating_sub(1),
                Some(Tecla::Derecha) => cur = (cur + 1).min(t.len()),
                Some(Tecla::Inicio | Tecla::Car('\x01')) => cur = 0,
                Some(Tecla::Fin | Tecla::Car('\x05')) => cur = t.len(),
                Some(Tecla::Car('\x15')) => {
                    t.clear();
                    cur = 0;
                }
                Some(Tecla::Car(c)) if imprimible(c) => {
                    t.insert(cur, c);
                    cur += 1;
                }
                _ => {}
            }
        }
        None
    }

    /// Elige con una tecla o un clic. `None` con Esc o q. Intro elige `defecto`, si lo hay.
    fn elegir(
        &mut self,
        titulo: &str,
        opciones: &[(char, &str)],
        detalle: &str,
        defecto: Option<char>,
    ) -> Option<char> {
        while !self.salir {
            self.componer();
            let (h, w) = (self.pantalla.alto, self.pantalla.ancho);
            let y = h.saturating_sub(opciones.len() + 1);
            let mut extra = if detalle.is_empty() { vec![] } else { partir(&limpio(detalle), w.max(2) - 1) };
            let cabe = y.saturating_sub(1).max(2);
            if extra.len() > cabe {
                // el final es lo que dice qué se abre
                extra.drain(..=extra.len() - cabe);
                extra.insert(0, "…".into());
            }
            let ini = y.saturating_sub(extra.len());
            (ini..h).for_each(|i| self.pantalla.tapar(i));
            self.pantalla.poner(ini, 0, titulo, TITULO);
            for (i, l) in extra.iter().enumerate() {
                self.pantalla.poner(ini + 1 + i, 0, l, NORMAL);
            }
            for (i, (t, n)) in opciones.iter().enumerate() {
                self.pantalla.poner(y + 1 + i, 0, &format!("{t}  {n}"), NORMAL);
            }
            self.pantalla.mostrar();
            match self.tecla_dialogo() {
                Some(Tecla::Esc | Tecla::Car('q')) => return None,
                Some(Tecla::Intro) if defecto.is_some() => return defecto,
                Some(Tecla::Clic { y: my, .. }) if my > y && my - y <= opciones.len() => {
                    return Some(opciones[my - y - 1].0);
                }
                Some(Tecla::Car(c)) => {
                    let c = c.to_ascii_lowercase();
                    if opciones.iter().any(|o| o.0 == c) {
                        return Some(c);
                    }
                }
                _ => {}
            }
        }
        None
    }

    // ---------- acciones ----------
    fn escribir(&mut self, texto: &str, intro: bool, bien: &str) -> bool {
        let r = self.der.escribir(texto, intro);
        let ok = r.is_ok();
        self.aviso = r.err().unwrap_or_else(|| bien.into());
        ok
    }

    fn abrir_app(&mut self, ruta: &Path) {
        let visto = examinar(ruta);
        if visto.estado == Estado::Avisa {
            let detalle = format!("Destino: {}", con_virgulilla(&visto.real, &self.casa));
            let ops = [('n', "No abrir (Intro)"), ('s', "Abrir igualmente")];
            if self.elegir(visto.motivo, &ops, &detalle, Some('n')) != Some('s') {
                self.aviso = "No se abrió.".into();
                return;
            }
        }
        if visto.estado == Estado::No {
            self.aviso = visto.motivo.into();
            return;
        }
        if examinar(ruta) != visto {
            self.aviso = "Ha cambiado: no lo abrí.".into();
            return;
        }
        let s = correr(Command::new("open").arg(&visto.real), 15);
        self.aviso = if s.ok() { "Abierto.".into() } else { ultima_linea(&s.err) };
    }

    fn usar(&mut self) {
        let i = self.limitar();
        let Some(dato) = self.filas.get(i).map(|f| f.dato.clone()) else { return };
        if self.seccion == MICROSOFT {
            self.info.clear();
        }
        match dato {
            Dato::Nada => {}
            Dato::Carpeta(r) => {
                let cd = format!("cd {}", citar(&r, &self.casa));
                if self.escribir(&cd, true, "La shell está en esta carpeta.") {
                    self.ir(r);
                }
            }
            Dato::Archivo(r) => {
                let ops = [('a', "Abrir con su app"), ('r', "Escribir su ruta"), ('n', "Cancelar")];
                match self.elegir(&limpio_os(r.file_name().unwrap_or_default()), &ops, "", None) {
                    Some('a') => self.abrir_app(&r),
                    Some('r') => self.escribir_ruta(&r),
                    _ => {}
                }
            }
            Dato::Comando(c) => {
                self.escribir(&c.comando, false, ESCRITO);
            }
            Dato::Cambio(r) => self.escribir_ruta(&r),
            Dato::Acceso(a) => self.acceso(a),
            Dato::Pwsh => {
                if self.der.mirar() && self.der.programa == "pwsh" {
                    self.aviso = "Ya está abierto a la derecha.".into();
                } else if self.escribir("pwsh -NoLogo", true, "PowerShell abierto.") {
                    self.der.enfocar();
                }
            }
            Dato::Herramienta(h) => {
                self.escribir(&format!("{h} --help"), false, ESCRITO);
            }
            Dato::Familia(i) => {
                if self.filtro[MICROSOFT].is_empty() {
                    if !self.abiertas.remove(&i) {
                        self.abiertas.insert(i);
                    }
                    self.filas_microsoft();
                }
            }
            Dato::Modulo(m) => {
                if self.ms.as_ref().is_some_and(|ms| ms.hay("pwsh")) {
                    self.usar_modulo(&m);
                } else {
                    self.aviso = "Falta PowerShell (pwsh).".into();
                }
            }
        }
    }

    fn escribir_ruta(&mut self, r: &Path) {
        self.escribir(&citar(r, &self.casa), false, "Ruta escrita a la derecha.");
    }

    fn usar_modulo(&mut self, m: &Modulo) {
        let n = &m.nombre;
        let mut ops = vec![('v', "Ver versiones"), ('n', "Cancelar")];
        if microsoft::nombre_seguro(n) {
            ops.splice(0..0, [('i', "Importar"), ('c', "Ver sus comandos")]);
        }
        let conjunto = microsoft::es_conjunto(n);
        let (r, bien) = match self.elegir(n, &ops, "", None) {
            Some('v') => {
                let w = self.pantalla.ancho.max(2) - 1;
                self.info = vec!["Versiones instaladas:".into()];
                self.info.extend(partir_palabras(&m.versiones.join(", "), w).into_iter().take(self.n - 1));
                return;
            }
            Some('i') => {
                let bien = if conjunto { "Escrito. Carga todo: tardará." } else { ESCRITO };
                (self.der.escribir_ps(&format!("Import-Module {n}"), true), bien)
            }
            Some('c') => {
                let todos = if conjunto { ".*" } else { "" };
                (self.der.escribir_ps(&format!("Get-Command -Module {n}{todos}"), false), ESCRITO)
            }
            _ => return,
        };
        self.aviso = r.err().unwrap_or_else(|| bien.into());
    }

    fn acceso(&mut self, a: Acceso) {
        self.info.clear();
        match a {
            Acceso::Claude => {
                if self.escribir("claude", true, "Claude Code abierto.") {
                    self.der.enfocar();
                }
            }
            Acceso::Fondo(grupo) => {
                let orden = ["-c", "source ~/.zshrc; fondo \"$1\"", "panel", grupo];
                let s = correr(Command::new("zsh").args(orden), 20);
                self.aviso = match ultima_linea(&s.err) {
                    _ if s.ok() => "Fondo cambiado.".into(),
                    e if e.is_empty() => "No se pudo.".into(),
                    e => e,
                };
            }
            Acceso::Finder => {
                self.seguir_derecha();
                let Some(real) = self.ruta.canonicalize().ok().filter(|r| r.is_dir()) else {
                    self.aviso = "Ya no existe.".into();
                    return;
                };
                let mut c = Command::new("open");
                if es_paquete(&real) {
                    c.arg("-R"); // `open` lanzaría una app: los paquetes solo se señalan
                }
                let s = correr(c.arg(&real), 15);
                self.aviso = if s.ok() { "Abierta en Finder.".into() } else { ultima_linea(&s.err) };
            }
            Acceso::Sistema => self.info = sistema::estado(&self.casa),
        }
    }

    /// Enseña otra carpeta y deja elegida la de antes, si está ahí.
    fn ir(&mut self, ruta: PathBuf) {
        let antes = std::mem::replace(&mut self.ruta, ruta);
        self.sel[CARPETAS] = 0;
        self.tope[CARPETAS] = 0;
        self.cargar_carpeta();
        let es = |f: &Fila| matches!(&f.dato, Dato::Carpeta(r) if *r == antes);
        if let Some(i) = self.filas.iter().skip(1).position(es) {
            self.sel[CARPETAS] = i + 1;
        }
    }

    fn nuevo_comando(&mut self, comando: &str, viejo: Option<&Comando>) {
        let com = self.pedir("Comando:", viejo.map_or(comando, |v| &v.comando));
        let com = com.unwrap_or_default().trim().to_string();
        let corto = primeros(&com, 30);
        let nom = if com.is_empty() { None } else { self.pedir("Nombre:", viejo.map_or(&corto, |v| &v.nombre)) };
        let Some(nom) = nom else {
            self.aviso = "Cancelado.".into();
            return;
        };
        let nombre = if nom.trim().is_empty() { corto } else { nom.trim().into() };
        self.cambiar(viejo, Some(Comando { nombre, comando: com }));
    }

    fn cambiar(&mut self, viejo: Option<&Comando>, nuevo: Option<Comando>) {
        let r = comandos::cambiar(&self.archivo_comandos, viejo, nuevo);
        self.aviso = r.map_or_else(|e| limpio(&e), String::from);
        self.cargar_comandos();
    }

    /// Al cambiar la ventana conserva mi ancho; si me quedo solo, salgo.
    fn redimension(&mut self) {
        self.pantalla.medir();
        let m = self.der.medidas();
        self.ajustar(m);
    }

    fn ajustar(&mut self, m: Option<Medidas>) {
        let Some(m) = m else { return };
        if m.paneles == 1 {
            self.salir = true;
        } else if m.ventana == self.ventana {
            if m.panel != self.puesto {
                // lo has movido tú con el ratón
                self.mi_ancho = m.panel;
                self.puesto = m.panel;
            }
        } else {
            self.ventana = m.ventana;
            self.puesto = self.mi_ancho.min((m.ventana * 2 / 5).max(18));
            if self.puesto != m.panel {
                self.der.mi_ancho(self.puesto);
            }
        }
    }

    fn clic(&mut self, x: usize, y: usize) {
        if y == 0 {
            if let Some(i) = self.zonas.iter().position(|(a, z)| (*a..*z).contains(&x)) {
                self.entrar(i);
            }
            return;
        }
        let s = self.seccion;
        if (self.y0..self.y0 + self.n).contains(&y) {
            let i = self.tope[s] + y - self.y0;
            if i < self.filas.len() {
                // primer clic selecciona, segundo clic usa
                if i == self.sel[s] {
                    self.usar();
                } else {
                    self.sel[s] = i;
                }
            }
        }
    }

    /// Pasa a la shell y le entrega lo que se haya tecleado justo después de Esc.
    fn a_la_shell(&mut self) {
        if !self.der.mirar() {
            return;
        }
        self.der.enfocar();
        let mut texto = String::new();
        while let Suceso::Tecla(Tecla::Car(c)) = self.entrada.tecla(Some(Duration::from_millis(40))) {
            if !imprimible(c) {
                break;
            }
            texto.push(c);
        }
        if !texto.is_empty() && self.der.libre {
            self.der.enviar(&texto);
        }
    }

    // ---------- teclas ----------
    pub fn bucle(&mut self) {
        // desde cuándo hay cambios en las carpetas vigiladas sin releer
        let mut pendiente: Option<Instant> = None;
        while !self.salir {
            self.dibujar();
            let espera = pendiente.map(|p| CALMA.min(TOPE.saturating_sub(p.elapsed())));
            match self.entrada.siguiente(espera) {
                Suceso::Tecla(t) => {
                    self.aviso.clear();
                    if self.seccion == MICROSOFT {
                        self.info.clear();
                    }
                    self.atender(t);
                }
                Suceso::Tamano => self.redimension(),
                Suceso::Cambio => {
                    pendiente.get_or_insert_with(Instant::now);
                }
                Suceso::Nada => {
                    pendiente = None;
                    self.cargar_microsoft();
                }
                Suceso::Listo => {
                    if let Some(m) = self.cargando.as_ref().and_then(|rx| rx.try_recv().ok()) {
                        self.modulos = m;
                        self.cargando = None;
                    }
                    if self.seccion == MODULOS {
                        self.filas_modulos();
                    }
                }
                Suceso::Adios => self.salir = true,
            }
            if self.seccion != MICROSOFT {
                pendiente = None;
            }
        }
    }

    fn atender(&mut self, t: Tecla) {
        let s = self.seccion;
        self.limitar();
        match t {
            Tecla::Clic { x, y } => self.clic(x, y),
            Tecla::RuedaArriba => self.sel[s] = self.sel[s].saturating_sub(3),
            Tecla::RuedaAbajo => self.sel[s] += 3,
            Tecla::Car('q' | '\x03') => self.salir = true,
            Tecla::Car(c @ '1'..='6') => self.entrar(c as usize - '1' as usize),
            Tecla::Esc => self.a_la_shell(),
            Tecla::Tab => self.entrar((s + 1) % 6),
            Tecla::MayusTab => self.entrar((s + 5) % 6),
            Tecla::Arriba | Tecla::Car('k') => self.sel[s] = self.sel[s].saturating_sub(1),
            Tecla::Abajo | Tecla::Car('j') => self.sel[s] += 1,
            Tecla::RePag => self.sel[s] = self.sel[s].saturating_sub(self.n),
            Tecla::AvPag => self.sel[s] += self.n,
            Tecla::Inicio => self.sel[s] = 0,
            Tecla::Fin => self.sel[s] = self.filas.len().saturating_sub(1),
            Tecla::Intro => self.usar(),
            Tecla::Car('r') => {
                if s == MODULOS && self.cargando.is_none() {
                    self.pedir_modulos();
                }
                if s == MICROSOFT {
                    self.ms_cache.clear();
                }
                self.entrar(s);
            }
            Tecla::Car('/') if [COMANDOS, MODULOS, MICROSOFT].contains(&s) => {
                let antes = self.filtro[s].clone();
                if let Some(f) = self.pedir("Buscar (vacío = todo):", &antes) {
                    self.filtro[s] = f.trim().into();
                    self.sel[s] = 0;
                    self.entrar(s);
                }
            }
            _ if s == CARPETAS => self.teclas_carpetas(t),
            _ if s == COMANDOS => self.teclas_comandos(t),
            _ => {}
        }
    }

    fn teclas_carpetas(&mut self, t: Tecla) {
        match t {
            Tecla::Izquierda | Tecla::Retroceso => {
                if let Some(p) = self.ruta.parent().map(Path::to_path_buf) {
                    self.ir(p);
                }
            }
            Tecla::Derecha => {
                if let Some(Dato::Carpeta(r)) = self.filas.get(self.sel[CARPETAS]).map(|f| f.dato.clone()) {
                    self.ir(r);
                }
            }
            Tecla::Car('.') => {
                self.ocultos = !self.ocultos;
                self.cargar_carpeta();
            }
            Tecla::Car('s') => {
                self.seguir_derecha();
                self.cargar_carpeta();
            }
            _ => {}
        }
    }

    fn teclas_comandos(&mut self, t: Tecla) {
        let elegido = match self.filas.get(self.sel[COMANDOS]).map(|f| &f.dato) {
            Some(Dato::Comando(c)) => Some(c.clone()),
            _ => None,
        };
        match (t, elegido) {
            (Tecla::Car('a'), _) => self.nuevo_comando("", None),
            (Tecla::Car('h'), _) => match comandos::ultimo_del_historial(&self.historial) {
                Some(u) => self.nuevo_comando(&u, None),
                None => self.aviso = "El historial está vacío.".into(),
            },
            (Tecla::Car('e'), Some(c)) => self.nuevo_comando("", Some(&c)),
            (Tecla::Car('x'), Some(c)) => {
                let titulo = format!("¿Borrar «{}»?", c.nombre);
                if self.elegir(&titulo, &[('s', "Borrar"), ('n', "Cancelar")], "", None) == Some('s') {
                    self.cambiar(Some(&c), None);
                }
            }
            _ => {}
        }
    }
}

/// Quita un prefijo sin distinguir mayúsculas.
fn sin_prefijo<'a>(s: &'a str, prefijo: &str) -> &'a str {
    match s.get(..prefijo.len()) {
        Some(p) if p.eq_ignore_ascii_case(prefijo) => &s[prefijo.len()..],
        _ => s,
    }
}
