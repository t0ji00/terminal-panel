//! Texto para mostrar en columnas y para escribir en la shell sin sorpresas.
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Falso para controles, invisibles, uso privado y códigos sin asignar.
pub fn imprimible(c: char) -> bool {
    match c {
        ' '..='~' => true,
        c if c.is_ascii() => false,
        // `escape_debug` escapa todo eso, pero también las tildes sueltas, que sí valen
        c => c.escape_debug().count() == 1 || (c.width() == Some(0) && !invisible(c)),
    }
}

/// Caracteres sin ancho que no son tildes: marcas de dirección, uniones, etiquetas y reservados.
fn invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}'
        | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
        | '\u{fff0}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e00ff}' | '\u{e01f0}'..='\u{e0fff}')
}

/// Texto apto para mostrar: lo que no se puede imprimir sale como `?`.
pub fn limpio(s: &str) -> String {
    s.chars().map(|c| if imprimible(c) { c } else { '?' }).collect()
}

/// Igual, desde bytes que pueden no ser UTF-8: un `?` por byte inválido.
pub fn limpio_bytes(b: &[u8]) -> String {
    let mut out = String::new();
    for trozo in b.utf8_chunks() {
        out += &limpio(trozo.valid());
        out.extend(trozo.invalid().iter().map(|_| '?'));
    }
    out
}

pub fn limpio_os(s: impl AsRef<OsStr>) -> String {
    limpio_bytes(s.as_ref().as_bytes())
}

/// Última línea con algo, limpia y corta: para enseñar errores de otros programas.
pub fn ultima_linea(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    primeros(&limpio(s.trim().rsplit('\n').next().unwrap_or("")), 80)
}

pub fn primeros(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn ancho(s: &str) -> usize {
    s.width()
}

/// Recorta por la derecha a `w` columnas, con `…` si no cabe.
pub fn recortar(s: &str, w: usize) -> String {
    if ancho(s) <= w {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        out.push(c);
        if ancho(&out) + 1 > w {
            out.pop();
            break;
        }
    }
    if w > 0 {
        out.push('…');
    }
    out
}

/// Recorta por la izquierda: en una ruta importa el final.
pub fn recortar_izq(s: &str, w: usize) -> String {
    if ancho(s) <= w {
        return s.to_string();
    }
    let mut resto = s;
    while !resto.is_empty() && ancho(resto) + 1 > w {
        resto = &resto[resto.chars().next().map_or(0, char::len_utf8)..];
    }
    format!("…{resto}")
}

/// Divide en líneas de `w` columnas sin perder nada.
pub fn partir(s: &str, w: usize) -> Vec<String> {
    let mut lineas = vec![String::new()];
    for c in s.chars() {
        let ultima = lineas.last_mut().expect("siempre hay una línea");
        ultima.push(c);
        if ancho(ultima) > w && ultima.chars().count() > 1 {
            ultima.pop();
            lineas.push(c.to_string());
        }
    }
    lineas
}

/// Divide por palabras; una palabra más larga que `w` se parte.
pub fn partir_palabras(s: &str, w: usize) -> Vec<String> {
    let mut lineas: Vec<String> = Vec::new();
    for palabra in s.split_whitespace() {
        match lineas.last_mut() {
            Some(l) if ancho(l) + 1 + ancho(palabra) <= w => {
                l.push(' ');
                l.push_str(palabra);
            }
            _ => lineas.extend(partir(palabra, w)),
        }
    }
    lineas
}

/// `~/…` si está dentro de la carpeta personal.
pub fn con_virgulilla(ruta: &Path, casa: &Path) -> String {
    match ruta.strip_prefix(casa) {
        Ok(r) if r.as_os_str().is_empty() => "~".into(),
        Ok(r) => format!("~/{}", limpio_os(r)),
        Err(_) => limpio_os(ruta),
    }
}

/// Escapa una ruta para zsh. Si lleva algo que no se imprime usa `$'\x..'`: nunca se envían esos bytes.
pub fn citar(ruta: &Path, casa: &Path) -> String {
    if let Ok(r) = ruta.strip_prefix(casa)
        && !r.as_os_str().is_empty()
    {
        return format!("~/{}", citar_bytes(r.as_os_str().as_bytes()));
    }
    citar_bytes(ruta.as_os_str().as_bytes())
}

fn citar_bytes(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) if s.chars().all(imprimible) => {
            let segura = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
            if !s.is_empty() && s.chars().all(segura) {
                s.to_string()
            } else {
                format!("'{}'", s.replace('\'', "'\"'\"'"))
            }
        }
        _ => {
            let mut out = String::from("$'");
            for &c in b {
                if c.is_ascii_alphanumeric() || b"/._- ,+=@%:~".contains(&c) {
                    out.push(c as char);
                } else {
                    out += &format!("\\x{c:02x}");
                }
            }
            out + "'"
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_se_imprime() {
        for c in ['a', '~', 'ñ', '日', '😀', '\u{301}', '\'', '"', '\\', '…'] {
            assert!(imprimible(c), "{c:?}");
        }
        for c in
            ['\0', '\n', '\x1b', '\x7f', '\u{85}', '\u{a0}', '\u{200b}', '\u{202e}', '\u{feff}', '\u{e000}', '\u{378}']
        {
            assert!(!imprimible(c), "{c:?}");
        }
        assert_eq!(limpio_bytes(b"a\xff\xc3(\xc3\xb1\n"), "a??(ñ?");
    }

    #[test]
    fn columnas() {
        assert_eq!(ancho("日本"), 4);
        assert_eq!(ancho("e\u{301}"), 1);
        assert_eq!(recortar("abcdef", 4), "abc…");
        assert_eq!(recortar("日本語", 4), "日…");
        assert_eq!(recortar("abc", 3), "abc");
        assert_eq!(recortar("abc", 0), "");
        assert_eq!(recortar_izq("abcdef", 4), "…def");
        assert_eq!(partir("日本語", 5), ["日本", "語"]);
        assert_eq!(partir("日本", 1), ["日", "本"]);
        assert_eq!(partir_palabras("1.0, 2.0, 3.0", 9), ["1.0, 2.0,", "3.0"]);
        for w in 1..12 {
            assert!(ancho(&recortar("a日😀e\u{301}bcdef", w)) <= w);
            assert!(ancho(&recortar_izq("a日😀e\u{301}bcdef", w)) <= w);
        }
    }

    #[test]
    fn escapado() {
        let casa = Path::new("/Users/x");
        let c = |s: &str| citar(Path::new(s), casa);
        assert_eq!(c("/tmp/a-b_c.txt"), "/tmp/a-b_c.txt");
        assert_eq!(c("/Users/x"), "/Users/x");
        assert_eq!(c("/Users/xy/a"), "/Users/xy/a");
        assert_eq!(c("/Users/x/con espacio"), "~/'con espacio'");
        assert_eq!(c("/a'b"), "'/a'\"'\"'b'");
        assert_eq!(c("/$(x)`y`;"), "'/$(x)`y`;'");
        assert_eq!(c("/ñ"), "'/ñ'");
        assert_eq!(c("/a\n'\\"), "$'/a\\x0a\\x27\\x5c'");
        assert_eq!(citar(Path::new(OsStr::from_bytes(b"/m\xff")), casa), "$'/m\\xff'");
    }
}
