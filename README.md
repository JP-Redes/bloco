<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="marca/logo-claro.png">
    <img src="marca/logo-escuro.png" alt="Bloco" width="300">
  </picture>
</p>

<p align="center">Seu semestre no IFC, aula por aula, no celular.</p>

<p align="center">
  <a href="https://github.com/JP-Redes/bloco/releases/latest"><img src="https://img.shields.io/github/v/release/JP-Redes/bloco?label=vers%C3%A3o&color=3BA55C" alt="Versão"></a>
  <a href="https://github.com/JP-Redes/bloco/actions/workflows/ci.yml"><img src="https://github.com/JP-Redes/bloco/actions/workflows/ci.yml/badge.svg" alt="Verificação"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-555" alt="Licença MIT"></a>
</p>

O Bloco é um aplicativo Android para o SIGAA do IFC (Instituto Federal Catarinense), escrito em Rust. Mostra a aula de agora, quantas faltas ainda cabem, notas, materiais, entregas e documentos.

> [!NOTE]
> Projeto independente de estudante, sem vínculo com o IFC. O app fala direto com o SIGAA: não existe servidor do Bloco no meio.

**[Instalar](#instalar)** · **[Recursos](#recursos)** · **[Limitações](#limitações)** · **[Privacidade](#privacidade)** · **[Desenvolver](#desenvolver)**

## Telas

| Hoje | Semana | Mês |
|---|---|---|
| ![Aula de agora e as próximas](docs/imagens/hoje.png) | ![Grade de aulas da semana](docs/imagens/semana.png) | ![Calendário do mês](docs/imagens/mes.png) |
| **Matérias** | **Faltas e notas** | **Fim do semestre, no tema claro** |
| ![Matérias do semestre](docs/imagens/materias.png) | ![Quantas faltas ainda cabem](docs/imagens/materia.png) | ![Resumo do semestre](docs/imagens/ferias.png) |

As telas usam dados fictícios.

## Recursos

**Dia a dia**
- **Aula de agora**, com a sala e quanto falta para acabar.
- **Semana e mês**, com aulas, prazos e as suas marcações.
- **Entregas**, com o que vence primeiro. Marque o que já enviou.
- **Avisos do SIGAA e dos professores** em um lugar só.

**Matérias**
- **Quantas faltas ainda cabem** em cada uma, com simulação.
- **Notas e boletim**, e a nota que falta para passar.
- **Materiais das aulas**: PDF, imagem e vídeo abrem no celular.
- **Plano de ensino e participantes**, também dos semestres anteriores.

**Documentos**
- **Declaração de vínculo, atestado de frequência e comprovante de matrícula.**
- **Dados pessoais**, com CPF e outros documentos mascarados.

**App**
- **Funciona sem internet** com os últimos dados salvos.
- **Notificações** de entregas do dia, faltas perto do limite e mudança de sala.
- **Tema claro e escuro.**
- **Aviso de versão nova**, com as novidades.
- **Demonstração** sem conta e sem internet.

## Instalar

Precisa do Android 8 ou mais novo.

1. No celular, baixe o `bloco.apk` da [última versão](https://github.com/JP-Redes/bloco/releases/latest).
2. Abra o arquivo e permita a instalação pelo navegador. O Play Protect pode avisar que não conhece o app.
3. Entre com o usuário e a senha do SIGAA, ou toque em **Ver demonstração**.

Baixe só por este endereço.

## Limitações

- **Só para alunos do IFC.** Outros SIGAA têm páginas diferentes.
- **Só Android**, e não está na Play Store.
- **Depende do SIGAA.** Fora do ar, o app mostra os últimos dados salvos. Se o SIGAA mudar, uma parte pode parar até sair uma versão nova.
- **Só consulta**: não envia tarefas nem faz matrícula.
- **A hora das aulas** vem do SIGAA quando ele informa. Se não, digite uma vez no Perfil.
- **Avisos de faltas e de sala** precisam da senha salva, e o Android pode atrasá-los.
- **A atualização é manual**: o app avisa, e você baixa.

## Privacidade

Sem anúncios, sem coleta de uso e sem servidor próprio.

- **A senha** vai do celular direto para o `sig.ifc.edu.br`, por conexão cifrada. Só fica guardada se você marcar "Salvar senha", cifrada com uma chave do Android Keystore.
- **Os dados** ficam na pasta privada do app, fora do backup.
- **O GitHub** é consultado para saber de versão nova e de aviso de manutenção. Nada seu é enviado.

Detalhes e limites em [Segurança](docs/SEGURANCA.md). Para relatar uma vulnerabilidade, veja [SECURITY.md](SECURITY.md).

## Desenvolver

Precisa do [Rust](https://rustup.rs), do alvo `wasm32-unknown-unknown` e do [Trunk](https://trunkrs.dev).

    cargo test -p sigaa -p nucleo -p bloco-ui --features sigaa/cliente
    cd app/ui && trunk serve

O segundo comando abre a interface no navegador, só com a demonstração. O APK é compilado e assinado pelo GitHub Actions: veja [Gerar o APK](docs/APK.md).

| Pasta | O que é |
|---|---|
| `crates/sigaa` | Leitores das páginas do SIGAA, regras de faltas, médias e horários, e o cliente HTTP |
| `crates/nucleo` | O app sem tela: sessão, dados salvos, downloads e avisos |
| `app/ui` | A interface, em WebAssembly |
| `app/src-tauri` | A casca do app |
| `app/plugins/aparelho` | Kotlin: cofre da senha, abrir arquivos, imprimir e notificações |

Achou um problema? Abra uma [issue](https://github.com/JP-Redes/bloco/issues), sem senha e sem dados pessoais.

## Créditos

Criado por [JP-Redes](https://github.com/JP-Redes).

- [Tauri](https://tauri.app) e [Leptos](https://leptos.dev): base do app e da interface.
- [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), de Mathieu Triay: fonte dos títulos, sob a licença OFL.
- [Figtree](https://github.com/erikdkennedy/figtree), de Erik Kennedy: fonte dos textos, sob a licença OFL.

## Licença

Código sob a licença [MIT](LICENSE).
