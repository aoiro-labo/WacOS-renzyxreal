//! O que o Safari guarda em %APPDATA%\Shell\Safari: favoritos, lista de leitura, histórico, ajustes, perfis e o
//! relatório de privacidade. Arquivos de texto com campos separados por tab (como os outros apps do WacOS).

use std::collections::HashMap;
use std::path::PathBuf;

pub fn pasta() -> PathBuf {
    let p = comum::data_path("Safari");
    let _ = std::fs::create_dir_all(&p);
    p
}
/// o perfil em uso: favoritos, histórico, Lista de Leitura, abas fixadas, sessão, privacidade e o vínculo com o
/// Chrome são de cada perfil (o "Personal" fica na raiz, como antes; os outros em perfis\<nome>)
static PERFIL: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
const DO_PERFIL: &[&str] = &["ext_verificado.txt", "grupos.txt", "abas_sem_grupo.txt", "permissoes.txt", "permissoes_ask.txt", "permissoes_padrao.txt", "bloqueadores_sites.txt", "autoplay_sites.txt", "popups_sites.txt", "rotas_sites.txt", "zoom_sites.txt", "leitor_sites.txt", "favoritos.txt", "leitura.txt", "historico.txt", "fixadas.txt", "sessao.txt", "privacidade.txt", "chrome.txt", "extensoes.txt", "extensoes_pendentes.txt", "extensoes_ocultas.txt", "extensoes_estado.txt"];

pub fn usar_perfil(p: &str) {
    *PERFIL.lock().unwrap() = p.to_string();
}
pub fn perfil_atual() -> String {
    PERFIL.lock().unwrap().clone()
}
/// roda `f` com outro perfil (importar para um perfil que não é o desta janela)
pub fn com_perfil<T>(p: &str, f: impl FnOnce() -> T) -> T {
    let antes = perfil_atual();
    usar_perfil(p);
    let r = f();
    usar_perfil(&antes);
    r
}
/// o nome do perfil sem caracteres que não cabem em nome de pasta
pub fn nome_seguro(p: &str) -> String {
    let s: String = p.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_').collect();
    let s = s.trim().to_string();
    if s.is_empty() {
        "Perfil".into()
    } else {
        s
    }
}
pub fn pasta_do_perfil() -> PathBuf {
    let p = perfil_atual();
    if p.is_empty() || p == "Personal" {
        pasta()
    } else {
        let d = pasta().join("perfis").join(nome_seguro(&p));
        let _ = std::fs::create_dir_all(&d);
        d
    }
}
fn arq(n: &str) -> PathBuf {
    if DO_PERFIL.contains(&n) {
        pasta_do_perfil().join(n)
    } else {
        pasta().join(n)
    }
}
fn ler(n: &str) -> Vec<String> {
    std::fs::read_to_string(arq(n)).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}
/// grava inteiro (num .tmp e troca, para não perder o arquivo se cair no meio)
fn gravar(n: &str, linhas: &[String]) {
    let p = arq(n);
    let tmp = p.with_extension("tmp");
    let mut s = linhas.join("\r\n");
    s.push_str("\r\n");
    if std::fs::write(&tmp, s).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}
fn limpa(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}
pub fn agora() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[derive(Clone, Default, Debug)]
pub struct Link {
    pub titulo: String,
    pub url: String,
    pub quando: i64,
    /// favoritos: a pasta ("" = solta); Lista de Leitura: lido e o arquivo da cópia offline
    pub pasta: String,
    pub lido: bool,
    pub offline: String,
}

// ---------------------------------------------------------------- favoritos
pub fn favoritos() -> Vec<Link> {
    let l = ler("favoritos.txt");
    if l.is_empty() && !arq("favoritos.txt").exists() {
        // os de fábrica, como os do Safari (sem marcas de terceiros no desenho: o ícone vem do site)
        let v: Vec<Link> = [
            ("Apple", "https://www.apple.com/"),
            ("Wikipedia", "https://www.wikipedia.org/"),
            ("YouTube", "https://www.youtube.com/"),
            ("GitHub", "https://github.com/renzyxreal/WacOS"),
            ("Google Maps", "https://maps.google.com/"),
            ("News", "https://news.google.com/"),
            ("Weather", "https://weather.com/"),
            ("Reddit", "https://www.reddit.com/"),
        ]
        .iter()
        .map(|(t, u)| Link { titulo: t.to_string(), url: u.to_string(), quando: 0, ..Default::default() })
        .collect();
        salvar_favoritos(&v);
        return v;
    }
    l.iter()
        .filter_map(|x| {
            let mut p = x.split('\t');
            let t = p.next()?.to_string();
            let u = p.next()?.to_string();
            let pasta = p.next().unwrap_or("").to_string();
            (!u.is_empty()).then_some(Link { titulo: t, url: u, quando: 0, pasta, ..Default::default() })
        })
        .collect()
}
pub fn salvar_favoritos(v: &[Link]) {
    gravar("favoritos.txt", &v.iter().map(|l| format!("{}\t{}\t{}", limpa(&l.titulo), limpa(&l.url), limpa(&l.pasta))).collect::<Vec<_>>());
}

// ---------------------------------------------------------------- lista de leitura
pub fn leitura() -> Vec<Link> {
    ler("leitura.txt")
        .iter()
        .filter_map(|x| {
            let mut p = x.split('\t');
            let t = p.next()?.to_string();
            let u = p.next()?.to_string();
            let q = p.next().and_then(|q| q.parse().ok()).unwrap_or(0);
            let lido = p.next() == Some("1");
            let offline = p.next().unwrap_or("").to_string();
            (!u.is_empty()).then_some(Link { titulo: t, url: u, quando: q, lido, offline, ..Default::default() })
        })
        .collect()
}
pub fn salvar_leitura(v: &[Link]) {
    gravar("leitura.txt", &v.iter().map(|l| format!("{}\t{}\t{}\t{}\t{}", limpa(&l.titulo), limpa(&l.url), l.quando, if l.lido { 1 } else { 0 }, limpa(&l.offline))).collect::<Vec<_>>());
}

/// as pastas dos favoritos, na ordem em que aparecem
pub fn pastas(v: &[Link]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in v {
        if !l.pasta.is_empty() && !out.contains(&l.pasta) {
            out.push(l.pasta.clone());
        }
    }
    out
}

/// favoritos em HTML (o formato que Safari, Chrome e Firefox exportam e importam)
pub fn exportar_html(v: &[Link]) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut o = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    for l in v.iter().filter(|l| l.pasta.is_empty()) {
        o.push_str(&format!("    <DT><A HREF=\"{}\">{}</A>\n", esc(&l.url), esc(&l.titulo)));
    }
    for p in pastas(v) {
        o.push_str(&format!("    <DT><H3>{}</H3>\n    <DL><p>\n", esc(&p)));
        for l in v.iter().filter(|l| l.pasta == p) {
            o.push_str(&format!("        <DT><A HREF=\"{}\">{}</A>\n", esc(&l.url), esc(&l.titulo)));
        }
        o.push_str("    </DL><p>\n");
    }
    o.push_str("</DL><p>\n");
    o
}
/// lê o HTML de favoritos (pastas de 1 nível; as de dentro ficam com o nome da de cima)
pub fn importar_html(s: &str) -> Vec<Link> {
    let des = |s: &str| s.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&#39;", "'").replace("&amp;", "&");
    let mut v = Vec::new();
    let mut pilha: Vec<String> = Vec::new();
    let mut pendente: Option<String> = None;
    let baixo = s.to_lowercase();
    let mut i = 0;
    while i < s.len() {
        let resto = &baixo[i..];
        if resto.starts_with("<h3") {
            if let (Some(a), Some(b)) = (resto.find('>'), resto.find("</h3>")) {
                pendente = Some(des(s[i + a + 1..i + b].trim()));
                i += b + 5;
                continue;
            }
        } else if resto.starts_with("<dl") {
            pilha.push(pendente.take().unwrap_or_default());
        } else if resto.starts_with("</dl") {
            pilha.pop();
        } else if resto.starts_with("<a ") {
            if let (Some(h), Some(a), Some(b)) = (resto.find("href=\""), resto.find('>'), resto.find("</a>")) {
                let u0 = i + h + 6;
                let u1 = s[u0..].find('"').map(|k| u0 + k).unwrap_or(u0);
                let url = des(&s[u0..u1]);
                let titulo = des(s[i + a + 1..i + b].trim());
                // a pasta de 1º nível dentro da raiz (pilha[0] = raiz, pilha[1] = barra/pasta)
                let pasta = pilha.iter().skip(1).find(|p| !p.is_empty() && !p.eq_ignore_ascii_case("Favorites Bar") && !p.eq_ignore_ascii_case("Bookmarks Bar") && !p.eq_ignore_ascii_case("Barra de favoritos")).cloned().unwrap_or_default();
                if url.starts_with("http") {
                    v.push(Link { titulo, url, pasta, ..Default::default() });
                }
                i += b + 4;
                continue;
            }
        }
        i += s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    v
}

pub fn historico() -> Vec<Link> {
    let mut v: Vec<Link> = ler("historico.txt")
        .iter()
        .filter_map(|x| {
            let mut p = x.splitn(3, '\t');
            let q = p.next()?.parse().ok()?;
            let t = p.next()?.to_string();
            let u = p.next()?.to_string();
            Some(Link { titulo: t, url: u, quando: q, ..Default::default() })
        })
        .collect();
    v.reverse();
    v
}
pub fn anotar_visita(titulo: &str, url: &str) {
    use std::io::Write;
    if url.is_empty() || url.starts_with("about:") || url.starts_with("data:") {
        return;
    }
    let p = arq("historico.txt");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = write!(f, "{}\t{}\t{}\r\n", agora(), limpa(titulo), limpa(url));
    }
    // apara de vez em quando
    if std::fs::metadata(&p).map(|m| m.len() > 1_500_000).unwrap_or(false) {
        let l = ler("historico.txt");
        let n = l.len();
        gravar("historico.txt", &l[n.saturating_sub(5000)..]);
    }
}
/// junta visitas importadas (do Chrome) ao histórico, em ordem de data, sem repetir a mesma visita
pub fn juntar_historico(novos: &[Link]) -> usize {
    let mut todos: Vec<(i64, String, String)> = ler("historico.txt")
        .iter()
        .filter_map(|x| {
            let mut p = x.splitn(3, '\t');
            let q = p.next()?.parse().ok()?;
            Some((q, p.next()?.to_string(), p.next()?.to_string()))
        })
        .collect();
    let mut vistos: std::collections::HashSet<(i64, String)> = todos.iter().map(|x| (x.0, x.2.clone())).collect();
    let mut n = 0;
    for l in novos {
        if l.url.is_empty() || !vistos.insert((l.quando, l.url.clone())) {
            continue;
        }
        todos.push((l.quando, limpa(&l.titulo), limpa(&l.url)));
        n += 1;
    }
    todos.sort_by_key(|x| x.0);
    let k = todos.len().saturating_sub(8000);
    gravar("historico.txt", &todos[k..].iter().map(|x| format!("{}\t{}\t{}", x.0, x.1, x.2)).collect::<Vec<_>>());
    n
}
/// favoritos importados: entram no fim, sem repetir endereço
pub fn juntar_favoritos(novos: &[Link]) -> usize {
    let mut v = favoritos();
    let mut n = 0;
    for l in novos {
        if l.url.is_empty() || v.iter().any(|f| f.url == l.url) {
            continue;
        }
        v.push(l.clone());
        n += 1;
    }
    if n > 0 {
        salvar_favoritos(&v);
    }
    n
}

// ---------------------------------------------------------------- vínculo com o Chrome (sincronização)
#[derive(Clone, Default, Debug)]
pub struct Vinculo {
    /// a pasta do perfil do Chrome ("Default", "Profile 1"...); vazio = sem vínculo
    pub pasta: String,
    pub nome: String,
    pub ultimo: i64,
    pub favoritos: bool,
    pub historico: bool,
    pub extensoes: bool,
}
pub fn vinculo() -> Vinculo {
    let mut v = Vinculo { favoritos: true, historico: true, extensoes: true, ..Default::default() };
    for l in ler("chrome.txt") {
        let Some((k, x)) = l.split_once('=') else { continue };
        match k {
            "pasta" => v.pasta = x.to_string(),
            "nome" => v.nome = x.to_string(),
            "ultimo" => v.ultimo = x.parse().unwrap_or(0),
            "favoritos" => v.favoritos = x == "1",
            "historico" => v.historico = x == "1",
            "extensoes" => v.extensoes = x == "1",
            _ => {}
        }
    }
    v
}
pub fn salvar_vinculo(v: &Vinculo) {
    let b = |x: bool| if x { "1" } else { "0" };
    gravar(
        "chrome.txt",
        &[
            format!("pasta={}", limpa(&v.pasta)),
            format!("nome={}", limpa(&v.nome)),
            format!("ultimo={}", v.ultimo),
            format!("favoritos={}", b(v.favoritos)),
            format!("historico={}", b(v.historico)),
            format!("extensoes={}", b(v.extensoes)),
        ],
    );
}

// ---------------------------------------------------------------- extensões
/// id da extensão no motor -> a pasta dela (o motor não diz onde está; o ícone e o popup vêm do manifest)
pub fn extensoes_pastas() -> Vec<(String, String)> {
    ler("extensoes.txt").iter().filter_map(|l| l.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string()))).collect()
}
pub fn salvar_extensoes_pastas(v: &[(String, String)]) {
    gravar("extensoes.txt", &v.iter().map(|(a, b)| format!("{a}\t{b}")).collect::<Vec<_>>());
}
/// extensões copiadas para um perfil que ainda não abriu (o motor só instala com o perfil aberto)
pub fn extensoes_pendentes() -> Vec<String> {
    ler("extensoes_pendentes.txt").into_iter().filter(|x| !x.trim().is_empty()).collect()
}
pub fn salvar_extensoes_pendentes(v: &[String]) {
    if v.is_empty() {
        let _ = std::fs::remove_file(arq("extensoes_pendentes.txt"));
    } else {
        gravar("extensoes_pendentes.txt", v);
    }
}

/// Ajustes > Geral > "Remover itens do histórico": tira as visitas mais velhas que `dias`
pub fn podar_historico(dias: i64) {
    if dias <= 0 {
        return;
    }
    let limite = agora() - dias * 86400;
    let l = ler("historico.txt");
    let v: Vec<String> = l.iter().filter(|x| x.split('\t').next().and_then(|q| q.parse::<i64>().ok()).is_some_and(|q| q >= limite)).cloned().collect();
    if v.len() != l.len() {
        gravar("historico.txt", &v);
    }
}
/// apaga um site do histórico (todas as visitas do endereço)
pub fn apagar_do_historico(url: &str) {
    let l = ler("historico.txt");
    let v: Vec<String> = l.iter().filter(|x| x.splitn(3, '\t').nth(2) != Some(url)).cloned().collect();
    gravar("historico.txt", &v);
}
/// pasta das cópias offline da Lista de Leitura
pub fn pasta_offline() -> PathBuf {
    let p = pasta_do_perfil().join("offline");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn limpar_historico() {
    let _ = std::fs::remove_file(arq("historico.txt"));
    let _ = std::fs::remove_file(arq("privacidade.txt"));
}
/// os sites mais visitados (por domínio), para a Página Inicial
pub fn frequentes(h: &[Link], n: usize) -> Vec<Link> {
    let mut cont: HashMap<String, (usize, Link)> = HashMap::new();
    for l in h {
        let d = dominio(&l.url);
        if d.is_empty() {
            continue;
        }
        let e = cont.entry(d).or_insert((0, l.clone()));
        e.0 += 1;
    }
    let mut v: Vec<(usize, Link)> = cont.into_values().collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.quando.cmp(&a.1.quando)));
    v.into_iter().take(n).map(|x| x.1).collect()
}

/// "https://www.exemplo.com/a" -> "exemplo.com"
pub fn dominio(url: &str) -> String {
    let s = url.split("://").nth(1).unwrap_or(url);
    let h = s.split(['/', '?', '#']).next().unwrap_or("");
    let h = h.rsplit('@').next().unwrap_or(h);
    let h = h.split(':').next().unwrap_or(h);
    h.trim_start_matches("www.").to_lowercase()
}

// ---------------------------------------------------------------- ajustes do Safari
#[derive(Clone, Debug)]
pub struct Ajustes {
    /// google | bing | duckduckgo | ecosia | yahoo
    pub motor: String,
    /// separado | compacto
    pub layout: String,
    pub barra_lateral: bool,
    pub cor_na_barra: bool,
    pub sempre_barra_abas: bool,
    pub barra_favoritos: bool,
    pub pagina_inicial: bool,
    pub inicial_frequentes: bool,
    pub inicial_privacidade: bool,
    pub inicial_leitura: bool,
    pub bloquear_rastreadores: bool,
    pub zoom: f64,
    /// nova | sessao (o Safari abre com uma janela nova ou com as janelas da última sessão)
    pub abrir_com: String,
    pub endereco_completo: bool,
    pub sugestoes: bool,
    pub menu_develop: bool,
    /// "" = a pasta Downloads do Windows
    pub pasta_downloads: String,
    pub perguntar_download: bool,
    /// dias que o histórico fica (0 = até apagar à mão)
    pub remover_hist_dias: i64,
    /// Página Inicial: imagem de fundo e "Abas Fechadas Recentemente"
    pub fundo_inicial: String,
    pub inicial_fechadas: bool,
    /// Lista de Leitura: guardar a página para ler offline ao adicionar
    pub leitura_offline: bool,
    /// Leitor: fonte (sistema, newyork, georgia, palatino), tamanho (px) e tema (auto, branco, sepia, cinza, preto)
    pub leitor_fonte: String,
    pub leitor_tam: i32,
    pub leitor_tema: String,
    /// Preenchimento Automático e Segurança
    pub autofill_senhas: bool,
    pub autofill_geral: bool,
    pub aviso_fraude: bool,
    pub javascript: bool,
    /// Websites > Pop-up Windows: "notify" (bloquear e avisar), "deny" (nao abrir) ou "allow"
    pub bloquear_popups: String,
    /// Página Inicial: mostrar os Favoritos
    pub inicial_favoritos: bool,
    /// janelas e abas novas abrem com: inicio (Página Inicial) | vazia | home (a página inicial escolhida)
    pub abrir_aba: String,
    pub homepage: String,
    /// Abas (como nos Ajustes do Safari do Mac): abrir páginas em abas em vez de janelas, fechar abas
    /// automaticamente, mostrar sempre o título do site na aba e os atalhos de navegação com ⌘
    pub paginas_em_abas: String,
    pub fechar_abas: String,
    pub titulo_na_aba: bool,
    pub cmd_click_nova_aba: bool,
    pub selecionar_nova_aba: bool,
    pub cmd_numero_abas: bool,
    /// Busca: sugestoes do motor/Safari, busca rapida, top hits e favoritos no campo
    pub sug_motor: bool,
    pub sug_safari: bool,
    pub busca_rapida: bool,
    pub top_hits: bool,
    pub campo_favoritos: bool,
    /// Privacidade: IP oculto, cookies, Apple Pay e medicao de anuncios
    pub ip_oculto: bool,
    pub bloquear_cookies: bool,
    pub apple_pay: bool,
    pub medicao_anuncios: bool,
    /// AutoFill: contatos e cartoes
    pub autofill_contatos: bool,
    pub autofill_cartoes: bool,
    /// Avancado: fonte minima, Tab, folha de estilo e codificacao
    pub fonte_minima_ativa: bool,
    pub fonte_minima: i32,
    pub tab_realce: bool,
    pub folha_estilo: String,
    pub codificacao: String,
    /// Senhas: alerta de vazamento; Websites/Extensoes: compartilhar entre dispositivos
    pub alerta_vazamento: bool,
    pub compartilhar_dispositivos: bool,
    /// Websites > Auto-Play: comportamento padrao dos sites sem ajuste proprio:
    /// "all" (todos), "sound" (nao reproduzir midia com som) ou "none" (nao reproduzir)
    pub autoplay_padrao: String,
    /// Websites > Notifications: permite que os sites pecam permissao para enviar notificacoes
    pub notificacoes_perguntar: bool,
}
impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            motor: "google".into(),
            layout: "separado".into(),
            barra_lateral: false,
            cor_na_barra: true,
            sempre_barra_abas: false,
            barra_favoritos: false,
            pagina_inicial: true,
            inicial_frequentes: true,
            inicial_privacidade: true,
            inicial_leitura: true,
            bloquear_rastreadores: true,
            zoom: 1.0,
            abrir_com: "nova".into(),
            endereco_completo: false,
            sugestoes: true,
            menu_develop: true,
            pasta_downloads: String::new(),
            perguntar_download: false,
            remover_hist_dias: 365,
            fundo_inicial: String::new(),
            inicial_fechadas: true,
            leitura_offline: true,
            leitor_fonte: "sistema".into(),
            leitor_tam: 20,
            leitor_tema: "auto".into(),
            autofill_senhas: true,
            autofill_geral: true,
            aviso_fraude: false,
            javascript: true,
            bloquear_popups: "notify".into(),
            inicial_favoritos: true,
            abrir_aba: "inicio".into(),
            homepage: String::new(),
            paginas_em_abas: "auto".into(),
            fechar_abas: "manual".into(),
            titulo_na_aba: false,
            cmd_click_nova_aba: true,
            selecionar_nova_aba: false,
            cmd_numero_abas: true,
            sug_motor: true,
            sug_safari: true,
            busca_rapida: true,
            top_hits: true,
            campo_favoritos: true,
            ip_oculto: true,
            bloquear_cookies: false,
            apple_pay: true,
            medicao_anuncios: true,
            autofill_contatos: true,
            autofill_cartoes: true,
            fonte_minima_ativa: false,
            fonte_minima: 9,
            tab_realce: false,
            folha_estilo: String::new(),
            codificacao: "shift_jis".into(),
            alerta_vazamento: true,
            compartilhar_dispositivos: true,
            autoplay_padrao: "sound".into(),
            notificacoes_perguntar: true,
        }
    }
}
pub fn ajustes() -> Ajustes {
    let mut a = Ajustes::default();
    for l in ler("ajustes.txt") {
        let Some((k, v)) = l.split_once('=') else { continue };
        let b = v.trim() == "1";
        match k.trim() {
            "motor" => a.motor = v.trim().into(),
            "layout" => a.layout = v.trim().into(),
            "barra_lateral" => a.barra_lateral = b,
            "cor_na_barra" => a.cor_na_barra = b,
            "sempre_barra_abas" => a.sempre_barra_abas = b,
            "barra_favoritos" => a.barra_favoritos = b,
            "pagina_inicial" => a.pagina_inicial = b,
            "inicial_frequentes" => a.inicial_frequentes = b,
            "inicial_privacidade" => a.inicial_privacidade = b,
            "inicial_leitura" => a.inicial_leitura = b,
            "bloquear_rastreadores" => a.bloquear_rastreadores = b,
            "zoom" => a.zoom = v.trim().parse().unwrap_or(1.0),
            "abrir_com" => a.abrir_com = v.trim().into(),
            "endereco_completo" => a.endereco_completo = b,
            "sugestoes" => a.sugestoes = b,
            "menu_develop" => a.menu_develop = b,
            "pasta_downloads" => a.pasta_downloads = v.trim().into(),
            "perguntar_download" => a.perguntar_download = b,
            "remover_hist_dias" => a.remover_hist_dias = v.trim().parse().unwrap_or(365),
            "fundo_inicial" => a.fundo_inicial = v.trim().into(),
            "inicial_fechadas" => a.inicial_fechadas = b,
            "leitura_offline" => a.leitura_offline = b,
            "leitor_fonte" => a.leitor_fonte = v.trim().into(),
            "leitor_tam" => a.leitor_tam = v.trim().parse().unwrap_or(20),
            "leitor_tema" => a.leitor_tema = v.trim().into(),
            "autofill_senhas" => a.autofill_senhas = b,
            "autofill_geral" => a.autofill_geral = b,
            "aviso_fraude" => a.aviso_fraude = b,
            "javascript" => a.javascript = b,
            "bloquear_popups" => {
                a.bloquear_popups = match v.trim() {
                    "0" | "false" | "allow" => "allow",
                    "deny" | "close" => "deny",
                    _ => "notify",
                }
                .into();
            }
            "inicial_favoritos" => a.inicial_favoritos = b,
            "abrir_aba" => a.abrir_aba = v.trim().into(),
            "homepage" => a.homepage = v.trim().into(),
            "paginas_em_abas" => a.paginas_em_abas = v.trim().into(),
            "fechar_abas" => a.fechar_abas = v.trim().into(),
            "titulo_na_aba" => a.titulo_na_aba = b,
            "cmd_click_nova_aba" => a.cmd_click_nova_aba = b,
            "selecionar_nova_aba" => a.selecionar_nova_aba = b,
            "cmd_numero_abas" => a.cmd_numero_abas = b,
            "sug_motor" => a.sug_motor = b,
            "sug_safari" => a.sug_safari = b,
            "busca_rapida" => a.busca_rapida = b,
            "top_hits" => a.top_hits = b,
            "campo_favoritos" => a.campo_favoritos = b,
            "ip_oculto" => a.ip_oculto = b,
            "bloquear_cookies" => a.bloquear_cookies = b,
            "apple_pay" => a.apple_pay = b,
            "medicao_anuncios" => a.medicao_anuncios = b,
            "autofill_contatos" => a.autofill_contatos = b,
            "autofill_cartoes" => a.autofill_cartoes = b,
            "fonte_minima_ativa" => a.fonte_minima_ativa = b,
            "fonte_minima" => a.fonte_minima = v.trim().parse().unwrap_or(9),
            "tab_realce" => a.tab_realce = b,
            "folha_estilo" => a.folha_estilo = v.trim().into(),
            "codificacao" => a.codificacao = v.trim().into(),
            "alerta_vazamento" => a.alerta_vazamento = b,
            "compartilhar_dispositivos" => a.compartilhar_dispositivos = b,
            "autoplay_padrao" => {
                a.autoplay_padrao = match v.trim() {
                    "1" | "true" | "allow" | "all" => "all",
                    "0" | "false" | "block" | "none" => "none",
                    _ => "sound",
                }
                .into();
            }
            "notificacoes_perguntar" => a.notificacoes_perguntar = b,
            _ => {}
        }
    }
    a
}
pub fn salvar_ajustes(a: &Ajustes) {
    let b = |x: bool| if x { "1" } else { "0" };
    gravar(
        "ajustes.txt",
        &[
            format!("motor={}", a.motor),
            format!("layout={}", a.layout),
            format!("barra_lateral={}", b(a.barra_lateral)),
            format!("cor_na_barra={}", b(a.cor_na_barra)),
            format!("sempre_barra_abas={}", b(a.sempre_barra_abas)),
            format!("barra_favoritos={}", b(a.barra_favoritos)),
            format!("pagina_inicial={}", b(a.pagina_inicial)),
            format!("inicial_frequentes={}", b(a.inicial_frequentes)),
            format!("inicial_privacidade={}", b(a.inicial_privacidade)),
            format!("inicial_leitura={}", b(a.inicial_leitura)),
            format!("bloquear_rastreadores={}", b(a.bloquear_rastreadores)),
            format!("zoom={}", a.zoom),
            format!("abrir_com={}", a.abrir_com),
            format!("endereco_completo={}", b(a.endereco_completo)),
            format!("sugestoes={}", b(a.sugestoes)),
            format!("menu_develop={}", b(a.menu_develop)),
            format!("pasta_downloads={}", a.pasta_downloads),
            format!("perguntar_download={}", b(a.perguntar_download)),
            format!("remover_hist_dias={}", a.remover_hist_dias),
            format!("fundo_inicial={}", a.fundo_inicial),
            format!("inicial_fechadas={}", b(a.inicial_fechadas)),
            format!("leitura_offline={}", b(a.leitura_offline)),
            format!("leitor_fonte={}", a.leitor_fonte),
            format!("leitor_tam={}", a.leitor_tam),
            format!("leitor_tema={}", a.leitor_tema),
            format!("autofill_senhas={}", b(a.autofill_senhas)),
            format!("autofill_geral={}", b(a.autofill_geral)),
            format!("aviso_fraude={}", b(a.aviso_fraude)),
            format!("javascript={}", b(a.javascript)),
            format!("bloquear_popups={}", a.bloquear_popups),
            format!("inicial_favoritos={}", b(a.inicial_favoritos)),
            format!("abrir_aba={}", a.abrir_aba),
            format!("homepage={}", limpa(&a.homepage)),
            format!("paginas_em_abas={}", a.paginas_em_abas),
            format!("fechar_abas={}", a.fechar_abas),
            format!("titulo_na_aba={}", b(a.titulo_na_aba)),
            format!("cmd_click_nova_aba={}", b(a.cmd_click_nova_aba)),
            format!("selecionar_nova_aba={}", b(a.selecionar_nova_aba)),
            format!("cmd_numero_abas={}", b(a.cmd_numero_abas)),
            format!("sug_motor={}", b(a.sug_motor)),
            format!("sug_safari={}", b(a.sug_safari)),
            format!("busca_rapida={}", b(a.busca_rapida)),
            format!("top_hits={}", b(a.top_hits)),
            format!("campo_favoritos={}", b(a.campo_favoritos)),
            format!("ip_oculto={}", b(a.ip_oculto)),
            format!("bloquear_cookies={}", b(a.bloquear_cookies)),
            format!("apple_pay={}", b(a.apple_pay)),
            format!("medicao_anuncios={}", b(a.medicao_anuncios)),
            format!("autofill_contatos={}", b(a.autofill_contatos)),
            format!("autofill_cartoes={}", b(a.autofill_cartoes)),
            format!("fonte_minima_ativa={}", b(a.fonte_minima_ativa)),
            format!("fonte_minima={}", a.fonte_minima),
            format!("tab_realce={}", b(a.tab_realce)),
            format!("folha_estilo={}", a.folha_estilo),
            format!("codificacao={}", a.codificacao),
            format!("alerta_vazamento={}", b(a.alerta_vazamento)),
            format!("compartilhar_dispositivos={}", b(a.compartilhar_dispositivos)),
            format!("autoplay_padrao={}", a.autoplay_padrao),
            format!("notificacoes_perguntar={}", b(a.notificacoes_perguntar)),
        ],
    );
}

pub const MOTORES: [(&str, &str, &str); 5] = [
    ("google", "Google", "https://www.google.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q="),
    ("yahoo", "Yahoo", "https://search.yahoo.com/search?p="),
];
pub fn nome_motor(m: &str) -> &'static str {
    MOTORES.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or("Google")
}

/// O que a pessoa digitou no campo: endereço ou busca
pub fn para_url(texto: &str, motor: &str) -> String {
    let t = texto.trim();
    if t.is_empty() {
        return String::new();
    }
    let low = t.to_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("file:") || low.starts_with("about:") || low.starts_with("edge:") || low.starts_with("view-source:") {
        return t.to_string();
    }
    if low.starts_with("localhost") || low.starts_with("127.") {
        return format!("http://{t}");
    }
    // um caminho do Windows
    if t.len() > 2 && t.as_bytes()[1] == b':' && (t.as_bytes()[2] == b'\\' || t.as_bytes()[2] == b'/') {
        return format!("file:///{}", t.replace('\\', "/"));
    }
    let tem_espaco = t.contains(' ');
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    let parece_dominio = !tem_espaco && host.contains('.') && !host.ends_with('.') && host.split('.').last().map(|x| x.len() >= 2 && x.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or(false);
    if parece_dominio {
        return format!("https://{t}");
    }
    let base = MOTORES.iter().find(|x| x.0 == motor).map(|x| x.2).unwrap_or(MOTORES[0].2);
    format!("{base}{}", codifica(t))
}
pub fn codifica(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            b' ' => o.push('+'),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}
/// a busca que gerou esta URL (para o campo mostrar o termo, como o Safari), se for do motor
pub fn termo_da_busca(url: &str) -> Option<String> {
    for (_, _, base) in MOTORES {
        if let Some(r) = url.strip_prefix(base) {
            let q = r.split('&').next().unwrap_or("");
            return Some(decodifica(q));
        }
    }
    None
}
fn decodifica(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            o.push(b' ');
        } else if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                o.push(v);
                i += 3;
                continue;
            }
            o.push(b[i]);
        } else {
            o.push(b[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

// ---------------------------------------------------------------- perfis
pub fn perfis() -> Vec<String> {
    let mut v: Vec<String> = ler("perfis.txt").into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    if !v.iter().any(|x| x == "Personal") {
        v.insert(0, "Personal".into());
    }
    v
}
pub fn salvar_perfis(v: &[String]) {
    gravar("perfis.txt", v);
}
/// dados visuais e de inicio de cada perfil (como no Safari 26: simbolo, cor, pasta de favoritos e o que abre
/// em janelas/abas novas). Ficam em perfis_meta.txt, uma linha por perfil, separados por tab.
#[derive(Clone)]
pub struct PerfilMeta {
    pub icone: String,
    pub cor: u32,
    pub favoritos: String,
    pub janela: String,
    pub aba: String,
}
impl Default for PerfilMeta {
    fn default() -> Self {
        PerfilMeta { icone: "person.fill".into(), cor: 0xA8D5A2, favoritos: String::new(), janela: String::new(), aba: String::new() }
    }
}
fn limpa_campo(s: &str) -> String {
    s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect::<String>().trim().to_string()
}
fn ler_perfis_meta() -> Vec<(String, PerfilMeta)> {
    ler("perfis_meta.txt")
        .iter()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let nome = p.next()?.trim().to_string();
            if nome.is_empty() {
                return None;
            }
            let icone = p.next().unwrap_or("").trim().to_string();
            let cor = u32::from_str_radix(p.next().unwrap_or("").trim(), 16).unwrap_or(0xA8D5A2);
            let favoritos = p.next().unwrap_or("").trim().to_string();
            let janela = p.next().unwrap_or("").trim().to_string();
            let aba = p.next().unwrap_or("").trim().to_string();
            let def = PerfilMeta::default();
            Some((nome, PerfilMeta { icone: if icone.is_empty() { def.icone } else { icone }, cor, favoritos, janela, aba }))
        })
        .collect()
}
pub fn perfil_meta(nome: &str) -> PerfilMeta {
    ler_perfis_meta().into_iter().find(|(n, _)| n == nome).map(|(_, m)| m).unwrap_or_default()
}
pub fn salvar_perfil_meta(nome: &str, m: &PerfilMeta) {
    let mut v = ler_perfis_meta();
    let m2 = PerfilMeta { icone: limpa_campo(&m.icone), cor: m.cor, favoritos: limpa_campo(&m.favoritos), janela: limpa_campo(&m.janela), aba: limpa_campo(&m.aba) };
    if let Some(x) = v.iter_mut().find(|(n, _)| n == nome) {
        x.1 = m2;
    } else {
        v.push((nome.to_string(), m2));
    }
    let linhas: Vec<String> = v.iter().map(|(n, m)| format!("{}\t{}\t{:06X}\t{}\t{}\t{}", limpa_campo(n), m.icone, m.cor, m.favoritos, m.janela, m.aba)).collect();
    gravar("perfis_meta.txt", &linhas);
}
pub fn remover_perfil_meta(nome: &str) {
    let mut v = ler_perfis_meta();
    v.retain(|(n, _)| n != nome);
    let linhas: Vec<String> = v.iter().map(|(n, m)| format!("{}\t{}\t{:06X}\t{}\t{}\t{}", limpa_campo(n), m.icone, m.cor, m.favoritos, m.janela, m.aba)).collect();
    gravar("perfis_meta.txt", &linhas);
}
/// nome valido para um perfil: nao vazio, sem caracteres que nao entram em nome de pasta
pub fn nome_perfil_valido(nome: &str) -> bool {
    let n = nome.trim();
    !n.is_empty() && n.chars().count() <= 40 && !n.chars().any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\t' | '\n' | '\r'))
}
/// nome livre parecido com `base` ("Perfil 2", "Perfil 3"...)
pub fn nome_perfil_livre(base: &str) -> String {
    let v = perfis();
    let b = if base.trim().is_empty() { "Perfil" } else { base.trim() };
    let mut k = v.len() + 1;
    loop {
        let n = format!("{b} {k}");
        if !v.iter().any(|x| x == &n) {
            return n;
        }
        k += 1;
    }
}
/// cria um perfil com o nome pedido (ou o mais parecido livre) e devolve o nome usado
pub fn criar_perfil(nome: &str) -> String {
    let mut v = perfis();
    let base = limpa_campo(nome);
    let mut n = if base.is_empty() { nome_perfil_livre("Perfil") } else { base };
    if v.iter().any(|x| x == &n) || n == "Personal" {
        n = nome_perfil_livre(&n);
    }
    v.push(n.clone());
    salvar_perfis(&v);
    n
}
/// renomeia um perfil (lista, pasta de dados e meta). "Personal" e nomes repetidos nao mudam.
pub fn renomear_perfil(antigo: &str, novo: &str) -> bool {
    let novo = limpa_campo(novo);
    if antigo == "Personal" || antigo == novo || !nome_perfil_valido(&novo) || novo == "Personal" {
        return false;
    }
    let mut v = perfis();
    if v.iter().any(|x| x == &novo) {
        return false;
    }
    let Some(i) = v.iter().position(|x| x == antigo) else { return false };
    let (sa, sn) = (nome_seguro(antigo), nome_seguro(&novo));
    if sa != sn {
        let dir = pasta().join("perfis");
        let (da, dn) = (dir.join(&sa), dir.join(&sn));
        if da.exists() {
            if dn.exists() {
                return false;
            }
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::rename(&da, &dn).is_err() {
                return false;
            }
        }
    }
    v[i] = novo.clone();
    salvar_perfis(&v);
    let mut metas = ler_perfis_meta();
    if let Some(x) = metas.iter_mut().find(|(n, _)| n == antigo) {
        x.0 = novo.clone();
        let linhas: Vec<String> = metas.iter().map(|(n, m)| format!("{}\t{}\t{:06X}\t{}\t{}\t{}", limpa_campo(n), m.icone, m.cor, m.favoritos, m.janela, m.aba)).collect();
        gravar("perfis_meta.txt", &linhas);
    }
    true
}
/// apaga um perfil (menos o "Personal" e o que esta em uso nesta janela)
pub fn remover_perfil(nome: &str) -> bool {
    if nome == "Personal" || nome == perfil_atual() {
        return false;
    }
    let mut v = perfis();
    let antes = v.len();
    v.retain(|x| x != nome);
    if v.len() == antes {
        return false;
    }
    salvar_perfis(&v);
    remover_perfil_meta(nome);
    let d = pasta().join("perfis").join(nome_seguro(nome));
    if d.exists() {
        let _ = std::fs::remove_dir_all(&d);
    }
    true
}

// ---------------------------------------------------------------- relatório de privacidade
/// rastreadores conhecidos (o Safari usa a lista do DuckDuckGo; esta é uma lista curta dos mais comuns)
pub const RASTREADORES: &[&str] = &[
    "doubleclick.net",
    "google-analytics.com",
    "googletagmanager.com",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "connect.facebook.net",
    "scorecardresearch.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "hotjar.com",
    "adnxs.com",
    "amazon-adsystem.com",
    "ads-twitter.com",
    "analytics.tiktok.com",
    "bat.bing.com",
    "quantserve.com",
    "rubiconproject.com",
    "pubmatic.com",
    "moatads.com",
    "chartbeat.com",
    "newrelic.com",
    "mixpanel.com",
    "segment.io",
    "clarity.ms",
];
/// (total bloqueado nos últimos 30 dias, por rastreador, sites com rastreadores)
pub fn privacidade() -> (usize, Vec<(String, usize)>, usize) {
    let corte = agora() - 30 * 86400;
    let mut por: HashMap<String, usize> = HashMap::new();
    let mut sites: std::collections::HashSet<String> = Default::default();
    let mut total = 0;
    for l in ler("privacidade.txt") {
        let mut p = l.split('\t');
        let (Some(q), Some(r), Some(s)) = (p.next().and_then(|q| q.parse::<i64>().ok()), p.next(), p.next()) else { continue };
        if q < corte {
            continue;
        }
        total += 1;
        *por.entry(r.to_string()).or_default() += 1;
        sites.insert(s.to_string());
    }
    let mut v: Vec<(String, usize)> = por.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    (total, v, sites.len())
}
pub fn anotar_rastreador(rastreador: &str, site: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(arq("privacidade.txt")) {
        let _ = write!(f, "{}\t{}\t{}\r\n", agora(), rastreador, site);
    }
}
pub fn rastreador_de(url: &str) -> Option<&'static str> {
    let h = dominio(url);
    RASTREADORES.iter().copied().find(|r| h == *r || h.ends_with(&format!(".{r}")))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn urls() {
        assert_eq!(para_url("apple.com", "google"), "https://apple.com");
        assert_eq!(para_url("gato preto", "bing"), "https://www.bing.com/search?q=gato+preto");
        assert_eq!(para_url("https://x.org/a b", "google"), "https://x.org/a b");
        assert_eq!(dominio("https://www.apple.com/mac"), "apple.com");
        assert_eq!(termo_da_busca("https://www.google.com/search?q=gato+preto&x=1").as_deref(), Some("gato preto"));
        assert_eq!(rastreador_de("https://stats.g.doubleclick.net/x"), Some("doubleclick.net"));
    }
}

// ---------------------------------------------------------------- abas fixadas e última sessão
/// abas fixadas: abrem sozinhas em toda janela nova (como no Safari)
pub fn fixadas() -> Vec<String> {
    ler("fixadas.txt").into_iter().filter(|s| !s.trim().is_empty()).collect()
}
pub fn salvar_fixadas(v: &[String]) {
    gravar("fixadas.txt", &v.iter().map(|s| limpa(s)).collect::<Vec<_>>());
}
/// as abas da última janela fechada (History > Reopen All Windows from Last Session)
/// a última sessão: um arquivo por janela (como o Chrome, todas as janelas abertas ao sair voltam juntas)
fn pasta_sessao() -> PathBuf {
    let p = pasta_do_perfil().join("sessao");
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn sessao() -> Vec<String> {
    let mut v: Vec<String> = ler("sessao.txt").into_iter().filter(|s| !s.trim().is_empty()).collect();
    if let Ok(rd) = std::fs::read_dir(pasta_sessao()) {
        let mut arqs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        arqs.sort();
        for a in arqs {
            if let Ok(s) = std::fs::read_to_string(&a) {
                v.extend(s.lines().filter(|l| !l.trim().is_empty()).map(str::to_string));
            }
        }
    }
    v
}
/// grava as abas desta janela na sessão (id = o processo)
pub fn salvar_sessao_janela(id: u32, v: &[String]) {
    let p = pasta_sessao().join(format!("{id}.txt"));
    if v.is_empty() {
        let _ = std::fs::remove_file(p);
    } else {
        let _ = std::fs::write(p, v.iter().map(|s| limpa(s)).collect::<Vec<_>>().join("\r\n"));
    }
}
/// esta janela foi fechada de propósito (ficaram outras): não volta na próxima abertura
pub fn apagar_sessao_janela(id: u32) {
    let _ = std::fs::remove_file(pasta_sessao().join(format!("{id}.txt")));
}
/// a sessão foi reaberta: começa uma nova
pub fn limpar_sessao() {
    let _ = std::fs::remove_file(arq("sessao.txt"));
    let _ = std::fs::remove_dir_all(pasta_sessao());
}

/// sugestões do campo de endereço: favoritos e histórico que batem com o que foi digitado
pub fn sugestoes(q: &str, favs: &[Link], hist: &[Link], max: usize) -> Vec<Link> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut vistos = std::collections::HashSet::new();
    let mut pontos: Vec<(i32, Link)> = Vec::new();
    let mut freq: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for l in hist {
        *freq.entry(l.url.clone()).or_default() += 1;
    }
    for (fav, l) in favs.iter().map(|l| (true, l)).chain(hist.iter().map(|l| (false, l))) {
        if !vistos.insert(l.url.clone()) {
            continue;
        }
        let d = dominio(&l.url).to_lowercase();
        let d_sem = d.trim_start_matches("www.").to_string();
        let t = l.titulo.to_lowercase();
        let u = l.url.to_lowercase();
        let mut p = if d_sem.starts_with(&q) || d.starts_with(&q) {
            100
        } else if t.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
            60
        } else if u.contains(&q) || t.contains(&q) {
            30
        } else {
            continue;
        };
        if fav {
            p += 20;
        }
        p += freq.get(&l.url).copied().unwrap_or(0).min(30);
        pontos.push((p, l.clone()));
    }
    pontos.sort_by(|a, b| b.0.cmp(&a.0));
    pontos.into_iter().take(max).map(|x| x.1).collect()
}

/// a URL da busca no motor escolhido (a linha "Buscar" das sugestões)
pub fn url_de_busca(q: &str, motor: &str) -> String {
    let base = MOTORES.iter().find(|x| x.0 == motor).map(|x| x.2).unwrap_or(MOTORES[0].2);
    format!("{base}{}", codifica(q.trim()))
}

/// extensões que não aparecem na barra (continuam ligadas)
pub fn extensoes_ocultas() -> Vec<String> {
    ler("extensoes_ocultas.txt").into_iter().filter(|x| !x.trim().is_empty()).collect()
}
pub fn salvar_extensoes_ocultas(v: &[String]) {
    gravar("extensoes_ocultas.txt", v);
}

// ---------------------------------------------------------------- Ajustes > Sites
/// permissões dadas por site: (domínio, tipo, permitido)
pub fn permissoes() -> Vec<(String, String, bool)> {
    ler("permissoes.txt")
        .iter()
        .filter_map(|l| {
            let mut p = l.split('\t');
            Some((p.next()?.to_string(), p.next()?.to_string(), p.next()? == "1"))
        })
        .collect()
}
pub fn salvar_permissoes(v: &[(String, String, bool)]) {
    gravar("permissoes.txt", &v.iter().map(|(d, k, s)| format!("{d}\t{k}\t{}", if *s { 1 } else { 0 })).collect::<Vec<_>>());
}
pub fn permissao(dom: &str, tipo: &str) -> Option<bool> {
    permissoes().into_iter().find(|x| x.0 == dom && x.1 == tipo).map(|x| x.2)
}
pub fn guardar_permissao(dom: &str, tipo: &str, sim: bool) {
    let mut v = permissoes();
    v.retain(|x| !(x.0 == dom && x.1 == tipo));
    v.push((dom.to_string(), tipo.to_string(), sim));
    salvar_permissoes(&v);
    // uma regra explicita de "confirmar" deixa de valer quando o site passa a permitir/negar
    let mut ask = ler_ask_sites();
    ask.retain(|(d, k)| !(d == dom && k == tipo));
    gravar_ask_sites(&ask);
}
/// zoom lembrado por site
pub fn zoom_sites() -> Vec<(String, f64)> {
    ler("zoom_sites.txt").iter().filter_map(|l| l.split_once('\t').and_then(|(d, z)| Some((d.to_string(), z.parse().ok()?)))).collect()
}
pub fn guardar_zoom(dom: &str, z: f64) {
    let mut v = zoom_sites();
    v.retain(|x| x.0 != dom);
    if (z - 1.0).abs() > 0.001 {
        v.push((dom.to_string(), z));
    }
    gravar("zoom_sites.txt", &v.iter().map(|(d, z)| format!("{d}\t{z}")).collect::<Vec<_>>());
}
pub fn remover_zoom(dom: &str) {
    guardar_zoom(dom, 1.0);
}
/// regra explicita de zoom por site (guardada mesmo quando coincide com o padrao ou e 100%)
pub fn guardar_zoom_site(dom: &str, z: f64) {
    let mut v = zoom_sites();
    v.retain(|x| x.0 != dom);
    v.push((dom.to_string(), z));
    gravar("zoom_sites.txt", &v.iter().map(|(d, z)| format!("{d}\t{z}")).collect::<Vec<_>>());
}
/// sites que abrem no Leitor sozinhos
pub fn leitor_sites() -> Vec<String> {
    ler("leitor_sites.txt").into_iter().filter(|x| !x.trim().is_empty()).collect()
}
pub fn alternar_leitor_site(dom: &str) {
    let mut v = leitor_sites();
    if v.iter().any(|x| x == dom) {
        v.retain(|x| x != dom);
    } else {
        v.push(dom.to_string());
    }
    gravar("leitor_sites.txt", &v);
}
/// Leitor automatico: liga/desliga um site (para o pop-up do painel Websites)
pub fn guardar_leitor_site(dom: &str, on: bool) {
    let mut v = leitor_sites();
    let tem = v.iter().any(|x| x == dom);
    if on && !tem {
        v.push(dom.to_string());
    }
    if !on && tem {
        v.retain(|x| x != dom);
    }
    gravar("leitor_sites.txt", &v);
}

// ---------------------------------------------------------------- permissoes por site e por tipo
/// comportamento padrao de um tipo de permissao: "ask" (confirmar), "allow" ou "deny".
/// Compartilhamento de tela nunca tem "sempre permitir" (so "ask" ou "deny").
pub fn permissao_padrao(tipo: &str) -> String {
    let v = ler("permissoes_padrao.txt")
        .iter()
        .find_map(|l| {
            let (k, val) = l.split_once('\t')?;
            (k == tipo).then(|| val.trim().to_string())
        })
        .unwrap_or_else(|| "ask".into());
    if tipo == "screen" && v == "allow" {
        "ask".into()
    } else {
        v
    }
}
pub fn guardar_permissao_padrao(tipo: &str, valor: &str) {
    let valor = if tipo == "screen" && valor == "allow" { "ask" } else { valor };
    let mut v: Vec<(String, String)> = ler("permissoes_padrao.txt")
        .iter()
        .filter_map(|l| {
            let (k, v) = l.split_once('\t')?;
            Some((k.to_string(), v.trim().to_string()))
        })
        .collect();
    v.retain(|(k, _)| k != tipo);
    if valor != "ask" {
        v.push((tipo.to_string(), valor.to_string()));
    }
    gravar("permissoes_padrao.txt", &v.iter().map(|(k, v)| format!("{k}\t{v}")).collect::<Vec<_>>());
}
/// regras explicitas "confirmar" por site (permissoes_ask.txt): permitem que um site especifico
/// pergunte mesmo quando o padrao do tipo e permitir ou negar
fn ler_ask_sites() -> Vec<(String, String)> {
    ler("permissoes_ask.txt")
        .iter()
        .filter_map(|l| {
            let (d, k) = l.split_once('\t')?;
            Some((d.trim().to_string(), k.trim().to_string()))
        })
        .filter(|(d, k)| !d.is_empty() && !k.is_empty())
        .collect()
}
fn gravar_ask_sites(v: &[(String, String)]) {
    gravar("permissoes_ask.txt", &v.iter().map(|(d, k)| format!("{d}\t{k}")).collect::<Vec<_>>());
}
/// todas as regras explicitas de "confirmar" por site (dominio, tipo)
pub fn permissoes_ask_lista() -> Vec<(String, String)> {
    ler_ask_sites()
}
/// estado explicito do site: Some("allow" | "deny" | "ask") ou None (usa o padrao do tipo)
pub fn permissao_estado(dom: &str, tipo: &str) -> Option<String> {
    if let Some(sim) = permissao(dom, tipo) {
        return Some(if sim { "allow" } else { "deny" }.into());
    }
    if ler_ask_sites().iter().any(|(d, k)| d == dom && k == tipo) {
        return Some("ask".into());
    }
    None
}
/// grava a regra explicita do site (allow/deny/ask); None remove a regra e o site volta ao padrao
pub fn guardar_permissao_site(dom: &str, tipo: &str, valor: Option<&str>) {
    let mut v = permissoes();
    v.retain(|x| !(x.0 == dom && x.1 == tipo));
    let mut ask = ler_ask_sites();
    ask.retain(|(d, k)| !(d == dom && k == tipo));
    match valor {
        Some("allow") if tipo != "screen" => v.push((dom.to_string(), tipo.to_string(), true)),
        Some("deny") => v.push((dom.to_string(), tipo.to_string(), false)),
        Some("ask") => ask.push((dom.to_string(), tipo.to_string())),
        _ => {}
    }
    salvar_permissoes(&v);
    gravar_ask_sites(&ask);
}
pub fn remover_permissao_site(dom: &str, tipo: &str) {
    guardar_permissao_site(dom, tipo, None);
}
pub fn remover_permissoes_site(dom: &str) {
    let mut v = permissoes();
    v.retain(|x| x.0 != dom);
    salvar_permissoes(&v);
    let mut ask = ler_ask_sites();
    ask.retain(|(d, _)| d != dom);
    gravar_ask_sites(&ask);
}

// ---------------------------------------------------------------- por site: bloqueador, autoplay, pop-ups e rotas
fn ler_mapa_bool(n: &str) -> Vec<(String, bool)> {
    ler(n)
        .iter()
        .filter_map(|l| {
            let (d, v) = l.split_once('\t')?;
            Some((d.trim().to_string(), v.trim() == "1"))
        })
        .filter(|(d, _)| !d.is_empty())
        .collect()
}
fn gravar_mapa_bool(n: &str, v: &[(String, bool)]) {
    gravar(n, &v.iter().map(|(d, b)| format!("{d}\t{}", if *b { 1 } else { 0 })).collect::<Vec<_>>());
}
fn ler_mapa_str(n: &str) -> Vec<(String, String)> {
    ler(n)
        .iter()
        .filter_map(|l| {
            let (d, v) = l.split_once('\t')?;
            Some((d.trim().to_string(), v.trim().to_string()))
        })
        .filter(|(d, _)| !d.is_empty())
        .collect()
}
fn gravar_mapa_str(n: &str, v: &[(String, String)]) {
    gravar(n, &v.iter().map(|(d, valor)| format!("{d}\t{valor}")).collect::<Vec<_>>());
}
fn norm_autoplay(v: &str) -> &str {
    match v {
        "1" | "true" | "allow" | "all" => "all",
        "0" | "false" | "block" | "none" => "none",
        _ => "sound",
    }
}
fn norm_popup(v: &str) -> &str {
    match v {
        "0" | "false" | "allow" => "allow",
        "deny" | "close" => "deny",
        _ => "notify",
    }
}
/// todas as regras explicitas de bloqueador de conteudo (dominio, ligado)
pub fn bloqueadores_lista() -> Vec<(String, bool)> {
    ler_mapa_bool("bloqueadores_sites.txt")
}
/// ajuste proprio do site para o bloqueador de conteudo (None = usa o padrao)
pub fn bloqueador_site(dom: &str) -> Option<bool> {
    ler_mapa_bool("bloqueadores_sites.txt").into_iter().find(|(d, _)| d == dom).map(|(_, b)| b)
}
pub fn bloqueador_ativo(dom: &str, padrao: bool) -> bool {
    bloqueador_site(dom).unwrap_or(padrao)
}
pub fn guardar_bloqueador_site(dom: &str, valor: Option<bool>) {
    let mut v = ler_mapa_bool("bloqueadores_sites.txt");
    v.retain(|(d, _)| d != dom);
    if let Some(b) = valor {
        v.push((dom.to_string(), b));
    }
    gravar_mapa_bool("bloqueadores_sites.txt", &v);
}
/// todas as regras explicitas de autoplay (dominio, "all" | "sound" | "none")
pub fn autoplay_lista() -> Vec<(String, String)> {
    ler_mapa_str("autoplay_sites.txt").into_iter().map(|(d, v)| (d, norm_autoplay(&v).to_string())).collect()
}
/// ajuste proprio do site para autoplay (None = usa o padrao)
pub fn autoplay_site(dom: &str) -> Option<String> {
    ler_mapa_str("autoplay_sites.txt").into_iter().find(|(d, _)| d == dom).map(|(_, v)| norm_autoplay(&v).to_string())
}
pub fn autoplay_modo(dom: &str, padrao: &str) -> String {
    autoplay_site(dom).unwrap_or_else(|| norm_autoplay(padrao).to_string())
}
pub fn guardar_autoplay_site(dom: &str, valor: Option<&str>) {
    let mut v = autoplay_lista();
    v.retain(|(d, _)| d != dom);
    if let Some(val) = valor {
        v.push((dom.to_string(), norm_autoplay(val).to_string()));
    }
    gravar_mapa_str("autoplay_sites.txt", &v);
}
/// todas as regras explicitas de pop-up (dominio, "notify" | "deny" | "allow")
pub fn popups_lista() -> Vec<(String, String)> {
    ler_mapa_str("popups_sites.txt").into_iter().map(|(d, v)| (d, norm_popup(&v).to_string())).collect()
}
pub fn popup_site(dom: &str) -> Option<String> {
    ler_mapa_str("popups_sites.txt").into_iter().find(|(d, _)| d == dom).map(|(_, v)| norm_popup(&v).to_string())
}
pub fn popup_modo(dom: &str, padrao: &str) -> String {
    popup_site(dom).unwrap_or_else(|| norm_popup(padrao).to_string())
}
pub fn guardar_popup_site(dom: &str, valor: Option<&str>) {
    let mut v = popups_lista();
    v.retain(|(d, _)| d != dom);
    if let Some(val) = valor {
        v.push((dom.to_string(), norm_popup(val).to_string()));
    }
    gravar_mapa_str("popups_sites.txt", &v);
}
/// regras de "abrir links com o perfil" (dominio -> nome interno do perfil)
pub fn rotas_lista() -> Vec<(String, String)> {
    ler_mapa_str("rotas_sites.txt")
}
pub fn rota_site(dom: &str) -> Option<String> {
    ler_mapa_str("rotas_sites.txt").into_iter().find(|(d, _)| d == dom).map(|(_, p)| p)
}
pub fn guardar_rota_site(dom: &str, perfil: Option<&str>) {
    let mut v = ler_mapa_str("rotas_sites.txt");
    v.retain(|(d, _)| d != dom);
    if let Some(p) = perfil {
        if !p.trim().is_empty() {
            v.push((dom.to_string(), p.trim().to_string()));
        }
    }
    gravar_mapa_str("rotas_sites.txt", &v);
}

// ---------------------------------------------------------------- extensoes: estado real + fila de comandos
/// fotografia das extensoes instaladas no perfil (para a janela de Ajustes, que nao tem motor WebView2)
pub fn ler_ext_estado() -> Vec<String> {
    ler("extensoes_estado.txt")
}
pub fn salvar_ext_estado(linhas: &[String]) {
    gravar("extensoes_estado.txt", linhas);
}
/// enfileira um comando para a janela do navegador do perfil (arquivo global, um comando por linha)
pub fn enfileirar_cmd_ext(perfil: &str, cmd: &str) {
    let mut v = ler("extensoes_cmd.txt");
    v.push(format!("{}\t{}", limpa_campo(perfil), cmd));
    gravar("extensoes_cmd.txt", &v);
}
/// tira da fila os comandos deste perfil (os dos outros perfis ficam)
pub fn pegar_cmds_ext(perfil: &str) -> Vec<String> {
    let todas = ler("extensoes_cmd.txt");
    let p = limpa_campo(perfil);
    let mut meus = Vec::new();
    let mut resto = Vec::new();
    for l in todas {
        if let Some((quem, cmd)) = l.split_once('\t') {
            if quem == p {
                meus.push(cmd.to_string());
            } else {
                resto.push(l);
            }
        }
    }
    if !meus.is_empty() {
        gravar("extensoes_cmd.txt", &resto);
    }
    meus
}

// ---------------------------------------------------------------- Grupos de Abas
/// (nome, endereços das abas)
pub fn grupos() -> Vec<(String, Vec<String>)> {
    ler("grupos.txt")
        .iter()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let n = p.next()?.to_string();
            (!n.is_empty()).then(|| (n, p.filter(|x| !x.is_empty()).map(str::to_string).collect()))
        })
        .collect()
}
pub fn salvar_grupos(v: &[(String, Vec<String>)]) {
    gravar("grupos.txt", &v.iter().map(|(n, us)| std::iter::once(limpa(n)).chain(us.iter().map(|u| limpa(u))).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>());
}
/// as abas da janela fora de qualquer grupo (voltam ao sair do grupo)
pub fn abas_sem_grupo() -> Vec<String> {
    ler("abas_sem_grupo.txt").into_iter().filter(|x| !x.is_empty()).collect()
}
pub fn salvar_abas_sem_grupo(v: &[String]) {
    gravar("abas_sem_grupo.txt", v);
}

/// quando as extensões foram conferidas na loja pela última vez
pub fn ext_verificado() -> i64 {
    ler("ext_verificado.txt").first().and_then(|x| x.trim().parse().ok()).unwrap_or(0)
}
pub fn marcar_ext_verificado() {
    gravar("ext_verificado.txt", &[agora().to_string()]);
}
