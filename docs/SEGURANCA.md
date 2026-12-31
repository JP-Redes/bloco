# Segurança

## Por onde passam os dados

O app conversa com dois endereços:

- `sig.ifc.edu.br`: login e todos os dados do aluno.
- GitHub (`JP-Redes/bloco`): versão nova e avisos de manutenção. Só leitura; nada do aluno é enviado.

Não há servidor do projeto, estatística de uso nem relatório automático de erros.

## Senha

- Fica na memória durante a sessão, para entrar de novo quando a do SIGAA terminar.
- Com "Salvar senha", é cifrada com AES-256-GCM. A chave fica no Android Keystore e não sai do aparelho.
- Se o SIGAA recusar, ela é apagada. Nada tenta de novo sozinho.
- Cinco recusas em 15 minutos travam novas tentativas no aparelho por um tempo.
- "Sair da conta" apaga os dados do SIGAA, os arquivos baixados e as notificações, e para a verificação que estiver em andamento. A senha salva continua cifrada no aparelho, para "Entrar como"; "Apagar a senha salva", na tela de login, a remove.

## Conexão

- Só HTTPS, com certificados conferidos contra as raízes da Mozilla embutidas no app. Certificados instalados no celular (por exemplo, por uma rede que inspeciona o tráfego) não são aceitos.
- Redirecionamento para fora do SIGAA é recusado.
- Respostas têm tempo e tamanho máximos.

## Interface

- Roda numa WebView com política de conteúdo que não permite acesso à internet. Tudo passa por comandos fixos em Rust.
- Texto do SIGAA entra como texto. O comprovante de matrícula é impresso em outra WebView, sem JavaScript, sem rede e sem acesso a arquivos.
- As notificações citam matéria, sala, prazo e faltas (nunca nota). Não aparecem na tela bloqueada.
- Links de professores abrem no navegador, e só `http` e `https`.

## O que fica no aparelho

- Turmas, notas, faltas, prazos e marcações, na pasta privada do app, **sem cifra própria** (valem a cifra e o bloqueio do Android).
- Arquivos baixados, no cache. Fora de backup e de transferência entre celulares.
- Sua foto, na mesma pasta, até você sair da conta ou tirá-la do SIGAA.
- Dados pessoais, participantes, plano e fotos de colegas nunca são gravados.

## O que o app não resolve

- Celular com root, com programa malicioso ou desbloqueado na mão de outra pessoa.
- Mudanças no SIGAA podem quebrar a leitura. Confira no SIGAA o que for decisivo, como faltas e notas finais.
- O simulador de notas supõe avaliações com o mesmo peso.
- APK de outro endereço pode ter sido alterado. Baixe só pelas Releases do projeto.
