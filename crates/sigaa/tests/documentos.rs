use sigaa::documentos::*;
use sigaa::html::{BASE, carregar, decodificar, url_do_sigaa};

#[test]
fn mascara_so_mostra_os_dois_ultimos() {
    assert_eq!(mascarar("123.456.789-20"), "*********20");
    assert_eq!(mascarar("12"), "12");
}

#[test]
fn dados_pessoais() {
    let p = ler_dados_pessoais(include_str!("paginas/perfil.html")).unwrap();
    assert_eq!(
        p.secoes.iter().map(|s| s.titulo.as_str()).collect::<Vec<_>>(),
        ["Dados gerais", "Documentos", "Endereço"]
    );
    assert_eq!(
        p.secoes[0].campos.iter().map(|c| c.rotulo.as_str()).collect::<Vec<_>>(),
        ["Matrícula", "Nome", "Sexo", "Estado civil"]
    );
    assert_eq!(p.secoes[1].campos[0].valor, "*********20");
    assert!(p.secoes[1].campos[1].valor.ends_with("*67"));
    let tudo = format!("{p:?}");
    assert!(!tudo.contains("123.456") && !tudo.contains("1.234.567"));
    assert_eq!(p.secoes[2].campos.len(), 1);
    assert_eq!(p.secoes[2].campos[0].valor, "Centro");
    let extra = "<tr><td>Dados bancários</td></tr><tr><th>Conta:</th><td>99887-1</td></tr><tr><td>Situação sócio-econômica</td></tr><tr><th>Renda:</th><td>R$ 1,00</td></tr></table>";
    let com = include_str!("paginas/perfil.html").replace("</table>", extra);
    let t = format!("{:?}", ler_dados_pessoais(&com).unwrap());
    assert!(t.contains("Centro") && !t.contains("99887") && !t.contains("Renda"), "banco e renda nem são lidos");
    assert!(ler_dados_pessoais("<body>nada</body>").unwrap().secoes.is_empty());
}

#[test]
fn dados_pessoais_em_formulario() {
    let html = r#"<body><table class="formulario">
<tr><th>Nome:</th><td>MARIA SOUZA LIMA</td></tr>
<tr><th>Sexo:</th><td><input type="radio" id="m"><label for="m">Masculino</label><input type="radio" id="f" checked><label for="f">Feminino</label></td></tr>
<tr><th>Cor:</th><td><label><input type="radio"> Azul</label><label><input type="radio" checked="checked"> Verde</label></td></tr>
<tr><td colspan="4">Documentos</td></tr>
<tr><th>CPF:</th><td><input type="text" value="123.456.789-20"><input type="hidden" value="segredo"></td></tr>
<tr><td colspan="4">Endereço</td></tr>
<tr><th>CEP:</th><td><input value="89000-000"> (clique na lupa para buscar)<script>var x = 1;</script></td></tr>
<tr><th>UF:</th><td><select><option value="1">AC</option><option value="2" selected="selected">SC</option></select></td>
<th>Município:</th><td><select><option>ABDON BATISTA</option><option selected>BLUMENAU</option><option>ZORTÉA</option></select></td></tr>
<tr><th>País:</th><td><select><option selected>-- SELECIONE --</option><option>BRASIL</option></select></td></tr>
<tr><th>Zona:</th><td><select><option>Rural</option><option>Urbana</option></select></td></tr>
<tr><td colspan="4">Contatos</td></tr>
<tr><th>Telefone:</th><td>(<input value="47">) <input value="3333-0000"> Celular: (<input value="">) <input value=""></td></tr>
<tr><th>Outro:</th><td>(<input>) <input> Celular: (<input value="47">) <input value="90000-0000"></td></tr>
</table></body>"#;
    let p = ler_dados_pessoais(html).unwrap();
    let campos: Vec<(&str, &str)> =
        p.secoes.iter().flat_map(|s| &s.campos).map(|c| (c.rotulo.as_str(), c.valor.as_str())).collect();
    assert_eq!(
        campos,
        [
            ("Nome", "MARIA SOUZA LIMA"),
            ("Sexo", "Feminino"),
            ("Cor", "Verde"),
            ("CPF", "*********20"),
            ("CEP", "89000-000"),
            ("UF", "SC"),
            ("Município", "BLUMENAU"),
            ("Telefone", "(47) 3333-0000"),
            ("Celular", "(47) 90000-0000"),
        ]
    );
}

#[test]
fn programa() {
    let p = ler_programa(
        "<body><table class=\"visualizacao\">
  <tr><th>Componente Curricular:</th><td>XYZ1721 - CABEAMENTO ESTRUTURADO</td></tr>
  <tr><th>Carga Horária:</th><td>90 horas</td></tr>
  <tr><th>Ementa:</th><td> Conceitos básicos de cabeamento. </td></tr>
  <tr><th>Modalidade:</th><td>Presencial</td></tr></table>
  <table class=\"programaRelatorio\"><tr><td> Ano-Período: 2026.2 </td></tr>
  <tr><th>Objetivos:</th></tr><tr><td> Implementar cabeamento. </td></tr>
  <tr><th>Conteúdo:</th><td>UNIDADE 1 - Meios<br>1.1 Cabos<br><br><br>UNIDADE 2 - Normas</td></tr></table></body>",
    )
    .unwrap();
    assert_eq!(p.componente.as_deref(), Some("XYZ1721 - CABEAMENTO ESTRUTURADO"));
    assert_eq!(
        (p.carga_horaria.as_deref(), p.modalidade.as_deref(), p.periodo.as_deref()),
        (Some("90 horas"), Some("Presencial"), Some("2026.2"))
    );
    assert_eq!(p.ementa.as_deref(), Some("Conceitos básicos de cabeamento."));
    assert_eq!(p.conteudo.as_deref(), Some("UNIDADE 1 - Meios\n1.1 Cabos\n\nUNIDADE 2 - Normas"));
}

/// Confere o resultado relendo a árvore, não procurando texto: uma palavra solta não é perigosa, uma tag é.
fn confere(out: &str) {
    let doc = carregar(out).unwrap();
    let mut estilos = 0;
    for n in doc.tree.root().descendants() {
        let Some(e) = n.value().as_element() else { continue };
        assert!(
            !["img", "script", "iframe", "svg", "math", "object", "embed", "link", "form", "input", "a"]
                .contains(&e.name()),
            "{} em {out}",
            e.name()
        );
        estilos += usize::from(e.name() == "style");
        for (k, v) in e.attrs() {
            assert!(!k.starts_with("on") && !["href", "src", "srcset", "background"].contains(&k), "{k}");
            if k == "style" {
                assert!(!v.contains('(') && !v.contains("//"), "{v}");
            }
        }
    }
    assert_eq!(estilos, 1, "só a nossa folha de estilo");
    assert!(out.contains(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">"
    ));
}

#[test]
fn relatorio_limpo() {
    let casos = [
        (
            r#"<html><head><link rel="stylesheet" href="http://x/a.css"><style>@import url(http://x/b.css); p{color:red}</style><script>roubar()</script></head><body onload="x()"><div id="conteudo"><p onclick="y()">ok <a href="javascript:z()">link</a></p><img src="/a.png"><form action="/x"><input name="a"></form><iframe src="http://x"></iframe></div><div>fora</div></body></html>"#,
            "link",
        ),
        (r#"<body><p style="background:url(http://x/y.png">ok</p></body>"#, "ok"),
        (
            r#"<body><div id="conteudo"><style></sty</stylele><img src=x onerror=alert(1)></style><p>ok</p></div></body>"#,
            "ok",
        ),
        (
            r#"<body><div id="conteudo"><style>\3c\3c/style/style><img src=x onerror=alert(1)></style><p>ok</p></div></body>"#,
            "ok",
        ),
        (
            r#"<body><div id="conteudo"><math><style>&lt;/sty&lt;/stylele&gt;&lt;img src=x onerror=alert(1)&gt;</style></math><p>ok</p></div></body>"#,
            "ok",
        ),
        (
            r#"<body><div id="conteudo"><svg><style>&lt;/style&gt;&lt;img src=x onerror=alert(1)&gt;</style></svg><p>ok</p></div></body>"#,
            "ok",
        ),
        (
            r#"<body><div id="conteudo"><p style="background-image:image-set('http://x/a.png' 1x);color:navy">ok</p></div></body>"#,
            "color:navy",
        ),
        (
            r#"<body><div id="conteudo"><p style="background:src('http://x/c.png');color:blue">ok</p></div></body>"#,
            "color:blue",
        ),
        (
            r#"<body><div id="conteudo"><table background="http://x/f.png"><tr><td style="color:blue;background:url(http://x/r.png)">Matrícula</td></tr></table><img srcset="http://x/a.png 2x"></div></body>"#,
            "color:blue",
        ),
        (
            r#"<body><div id="conteudo"><p style="background:u\72 l(http://x/c.png);color:green">ok</p></div></body>"#,
            "color:green",
        ),
        (r#"<body><div id="conteudo"><p>&lt;img src=x onerror=alert(1)&gt; ok</p></div></body>"#, "&lt;img"),
    ];
    for (html, fica) in casos {
        let out = sanitizar_relatorio(html).unwrap();
        confere(&out);
        assert!(out.contains(fica), "{fica} em {out}");
        assert!(!out.contains("fora") && !out.contains("roubar") && !out.contains("color:red"));
    }
}

#[test]
fn mensagem_do_sigaa() {
    assert_eq!(
        mensagem_de_erro(r#"<div id="painel-erros"><ul><li>Prazo  encerrado.</li></ul></div>"#).as_deref(),
        Some("Prazo encerrado.")
    );
    assert_eq!(
        mensagem_de_erro("<body>Usuário não autorizado a realizar esta operação.</body>").as_deref(),
        Some("Usuário não autorizado a realizar esta operação.")
    );
    assert_eq!(mensagem_de_erro("<body>oi</body>"), None);
}

#[test]
fn utf8_e_latin1() {
    assert_eq!(decodificar("Matrícula — Nível".as_bytes()), "Matrícula — Nível");
    assert_eq!(decodificar(b"Matr\xedcula N\xedvel Avalia\xe7\xf5es"), "Matrícula Nível Avaliações");
}

#[test]
fn so_fala_com_o_sigaa() {
    let b = "https://sig.exemplo.br";
    let ok = |u| url_do_sigaa(u, b).map(String::from);
    assert_eq!(ok("http://sig.exemplo.br/sigaa/x.jsf?a=1").as_deref(), Some("https://sig.exemplo.br/sigaa/x.jsf?a=1"));
    assert_eq!(ok("/sigaa/x.jsf").as_deref(), Some("https://sig.exemplo.br/sigaa/x.jsf"));
    for ruim in [
        "https://outro.br/",
        "//outro.br/x",
        "http://sig.exemplo.br:8080/",
        "https://sig.exemplo.br.outro.br/",
        "http://sig.exemplo.br@outro.br/",
        "https://a:b@sig.exemplo.br/",
        "ftp://sig.exemplo.br/",
        "javascript:x()",
    ] {
        assert_eq!(ok(ruim), None, "{ruim}");
    }
    assert!(BASE.starts_with("https://"));
}
