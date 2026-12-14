# Especificação — LangLoc

Status: etapas 1 a 6 feitas; o APK de Android já é gerado, mas ainda não foi testado num aparelho. Licença MIT.

## 1. Ideia

Um app leve, sem servidor e sem conta, para traduzir jogos e projetos indie.
O dev e os tradutores baixam o mesmo app. Os textos vão e voltam como **um arquivo único** (o *pacote*).
Roda em Windows, Mac, Linux e, depois, Android.

Concorrentes (Crowdin, Weblate, Lokalise) são sites: precisam de conta, internet e quase sempre de plano pago.
O espaço deste app é o oposto: offline, um arquivo, de graça.

## 2. Papéis

- **Dev**: importa os textos do jogo (qualquer formato suportado), arruma, gera pacotes para tradutores, recebe de volta, junta e exporta de volta para o formato do jogo.
- **Tradutor**: abre o pacote, traduz para a língua dele, devolve o pacote.
- **Revisor**: abre o pacote, sugere mudanças numa língua que já existe (com motivo), devolve. O dev aceita ou recusa cada sugestão.

## 3. O pacote

Um arquivo só, com tudo que o tradutor precisa: textos, contexto, limite de caracteres, variáveis, categorias.
Por dentro é JSON (legível, dá para versionar no git). A extensão é `.langloc`,
para que um clique duplo abra o app e não se confunda com os arquivos do jogo.

O **projeto do dev é um pacote também**, só que com todas as línguas. O que vai para um tradutor é um recorte
dele (algumas línguas, algumas categorias). Um formato só para tudo.

### Nome do arquivo

```
<projeto>-<língua>-<versão>.langloc                     pacote publicado pelo dev
<projeto>-<língua>-<versão>-trad-<autor>.langloc        tradução devolvida
<projeto>-<língua>-<versão>-rev-<autor>.langloc         revisão devolvida
```

Exemplo: `lanterna-fr-0.1.0-trad-Fulano.langloc` = francês feito em cima da versão 0.1.0.

O nome é só para humanos. Versão, língua, autor e tipo também ficam **dentro** do arquivo; o app confia no que está dentro.

### Versão

- A versão é do conjunto de textos originais do projeto (`0.1.0`, `0.1.1`...).
- **Só o dev muda a versão.** Ao publicar um pacote com mudanças desde a última versão, o app sugere a próxima (o dev pode trocar).
- Tradutores e revisores nunca mudam a versão: o arquivo deles diz "feito em cima da 0.1.0".
- O app guarda cada versão publicada numa pasta de histórico do projeto.

### Conteúdo (esboço)

```json
{
  "format": "langloc/1",
  "project": { "id": "c0ffee-uuid", "name": "Lanterna Perdida" },
  "version": "0.1.0",
  "purpose": "project | translation | review",
  "language": "fr",
  "author": "Fulano",
  "created": "2026-12-14T15:00:00Z",
  "source_language": "pt-BR",
  "languages": { "pt-BR": "Português (Brasil)", "en": "English", "fr": "Français" },
  "categories": [ { "id": "ui", "group": "Menus" }, { "id": "dialogo", "group": "História" } ],
  "entries": {
    "menu.play": {
      "category": "ui",
      "max": 12,
      "vars": { "n": 3 },
      "texts": {
        "pt-BR": { "text": "Jogar", "context": "Botão do menu principal" },
        "en":    { "text": "Play", "context": "Main menu button", "from": "pt-BR", "from_text": "Jogar", "by": "Ciclano" },
        "fr":    { "text": "Jouer", "from": "en", "from_text": "Play", "by": "Fulano" }
      }
    }
  },
  "origin": { "format": "json-nested", "files": { "en": "lang/en.json" } }
}
```

- `project.id` impede juntar pacote de um jogo com outro.
- `from` / `from_text` / `from_context`: de qual língua e de qual texto aquela tradução saiu. Se o original mudou depois, o app marca "revisar".
- `by`: quem traduziu cada texto. Serve para **gerar os créditos** por língua.
- `origin`: como os textos foram importados, para exportar de volta no mesmo formato.
- Plurais: um texto pode ter formas (`one`, `few`, `many`, `other`) em vez de `text`. Necessário para PO, i18next e ARB.
- Em pacotes `review`, cada texto pode ter `suggestion` com `text`, `context` e `reason`.

## 4. Língua ponte

Cada tradução diz de qual língua saiu (`from`). Exemplo: o dev é alemão, escreve em alemão; um tradutor faz o inglês
e escreve contexto em inglês; os outros tradutores leem do inglês (ou do alemão, se souberem).
O tradutor escolhe a língua de referência ao começar; o app mostra o contexto da melhor língua disponível.

## 5. Fluxo

1. **Dev importa** os textos do jogo (seção 7) ou abre um pacote existente. Arruma o que precisar, inclusive com a tela de revisão.
2. **Dev publica**: escolhe a língua alvo e, se quiser, só algumas categorias (ex.: Fulano fica com menus e UI, Ciclano com diálogos). O app gera o pacote.
3. **Tradutor/revisor** abre o pacote, trabalha, salva. O app gera o arquivo de devolução com o nome certo.
4. **Dev recebe** um ou vários arquivos e importa todos de uma vez (seção 6).
5. **Dev exporta** de volta para o formato do jogo.

## 6. Juntar várias devoluções

O dev importa N arquivos do mesmo projeto. Para cada texto de cada língua, comparando com o projeto atual:

- Só um arquivo mudou o texto: entra direto.
- Vários mudaram para o **mesmo** valor: entra direto.
- Vários mudaram para valores **diferentes**: vai para a aba **Conflitos**, que mostra cada versão com o autor; o dev escolhe uma ou edita.
- Revisões não entram direto: viram sugestões (aceitar/recusar, como hoje). Duas sugestões diferentes para o mesmo texto aparecem lado a lado.
- Tradução feita em cima de uma versão antiga: entra, mas os textos cujo original mudou desde então ficam marcados "revisar".

Nada é aplicado até o dev clicar em "Aplicar". Antes de aplicar, o app guarda a versão atual no histórico.

## 7. Formatos de entrada e saída

Cada formato importa para o pacote e exporta de volta, **mantendo ordem, estrutura e campos que o app não conhece**.

| Formato | Quem usa | Contexto vem de |
|---|---|---|
| JSON chave → texto (simples e aninhado) | maioria dos jogos indie, i18next | — |
| ARB | Flutter | `@chave.description` |
| `messages.json` | extensões de navegador | `description` |
| CSV (chave, línguas em colunas) | Godot, Unity, planilhas | coluna opcional de contexto |
| PO / POT | Godot, gettext, open source | comentários `#.`; `msgctxt` faz parte da chave |
| XLIFF 1.2 e 2.0 | Xcode, Angular, programas de tradutor profissional | `<note>` |
| JSON de catálogo (`catalog.json` + um arquivo por língua) | projetos com catálogo de chaves | `context` |
| JSON de registros (lista de diálogos, objetos com campo por língua) | bancos de diálogo, itens | campo que o dev escolhe |

Na importação o app adivinha o formato, as línguas (pelo nome dos arquivos: `fr.json`, `strings.de.json`, `_locales/fr/`, `locale/fr/LC_MESSAGES/`) e as colunas; o dev confere numa janela e corrige o que precisar.
O `.langloc` guarda de onde veio (`origin`), e "Exportar para o jogo" grava os mesmos arquivos de volta. **O jogo nunca lê o `.langloc`**: ele é o arquivo de trabalho, como o `.psd` para o `.png`.

## 8. Recursos do editor

- Tradução lado a lado com o original e o contexto; contexto opcional.
- Variáveis `{n}`, `%s`, `%1$d`, `$x$` com exemplo e aviso se sumirem do texto ou aparecerem sem existir no original.
- Limite de caracteres com contador (contando caracteres visíveis, não bytes).
- Marcação "o original mudou, revisar".
- Revisão com motivo; aceitar/recusar sugestões.
- Categorias e grupos; categorias internas escondidas do tradutor.
- Progresso por língua (textos e contextos).
- Busca (Ctrl+F), próximo vazio (Ctrl+Enter), rascunho automático, histórico de versões.
- Interface do app em português e inglês (e outras, traduzidas pelo próprio app).

## 9. Tecnologia

**Tauri 2**: núcleo em Rust, interface em HTML/CSS/TypeScript usando o navegador que o sistema já tem.

- Um só código para Windows, Mac, Linux e Android (iOS também é possível).
- App de poucos MB, sem levar um navegador junto como o Electron.
- Núcleo (`core/`, Rust puro): pacote, formatos, junção, validação. Testado com `cargo test`, sem interface.
- Interface (`app/`): telas. HTML/CSS facilita deixar bonito.

Alternativas descartadas: Flutter (bom no Android, mas Dart e app maior), egui/Slint (Rust puro, mas interface mais crua e Android mais fraco).

Distribuição: `.exe`/`.msi` (Windows), `.dmg` (Mac), AppImage/`.deb` (Linux), `.apk` (Android).
Os builds de todas as plataformas podem sair automáticos pelo GitHub Actions.

Avisos de "editor desconhecido" continuam até o app ser assinado (Windows: certificado pago; Mac: conta Apple Developer, US$ 99/ano, senão o Mac bloqueia com mais força que o Windows).

## 10. Etapas

1. Núcleo Rust: pacote, JSON simples/aninhado, formato de catálogo, testes.
2. App desktop: telas para traduzir, revisar, sugestões, busca, rascunho, histórico.
3. Publicar pacotes por língua/categoria, juntar devoluções, aba de conflitos, créditos.
4. CSV, PO, XLIFF, ARB, JSON genérico.
5. Android.
6. Guia de boas práticas (como escrever textos fáceis de traduzir) e página do projeto.

## 11. Interface em vários idiomas

Os textos do próprio app ficam em `ui/i18n/ui.langloc`, no formato do LangLoc, com contexto em cada texto.
Quem quiser traduzir o app abre esse arquivo no próprio LangLoc. Nomes de idiomas vêm do sistema (`Intl.DisplayNames`),
fontes cobrem chinês, japonês, coreano e árabe, e o layout espelha sozinho em idiomas da direita para a esquerda.

## 12. Em aberto

- Variáveis: hoje o app reconhece `{x}`, `%s`/`%d`/`%1$s` e `$x$`. ICU com plural (`{n, plural, ...}`) ainda aparece como texto comum.
- CSV com chave repetida: a segunda ganha `#2` na chave (raro; resolver se alguém precisar).
- Lista de textos desenha todas as linhas; para jogos com dezenas de milhares de falas, trocar por lista virtual.
- Android: os arquivos chegam como `content://`; abrir e salvar por esse caminho ainda precisa ser testado no aparelho.
