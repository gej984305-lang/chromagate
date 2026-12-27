# ChromaGate

[English](README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Polski](README.pl.md) | Português | [Türkçe](README.tr.md)

ChromaGate é um aplicativo para Windows que altera a cor e a gama do monitor para um jogo ou programa específico. Quando você entra no jogo, a predefinição dele é ativada. Quando você sai, a cor anterior volta.

A interface oferece suporte a russo, inglês, alemão, espanhol, francês, polonês, português e turco. Ela usa automaticamente o idioma do Windows na primeira abertura, e você pode alterá-lo na aba "Avançado".

## O que ele faz

- Guarda predefinições para cada jogo com temperatura de cor, brilho, matiz, contraste, saturação e gama.
- Ativa a predefinição quando a janela do jogo está ativa, no monitor em que ela estiver.
- Reconhece a janela pelo nome do `.exe`, título (completo ou parcial) ou expressão regular. Cada predefinição pode ter seu próprio programa.
- Alterna predefinições por teclas, combinações ou botões do mouse.
- Mostra a cor normal enquanto você segura a tecla de comparação.
- Mostra uma prévia aproximada em tempo real usando um quadro da janela do programa.
- Exporta e importa predefinições e perfis em JSON, além de perfis como códigos de texto `CG2:`.
- Fica na bandeja do sistema e pode iniciar com o Windows.
- Permite deixar monitores escolhidos sem alteração.

## Suporte a placas de vídeo

| Ajuste | AMD | NVIDIA | Outras |
| --- | --- | --- | --- |
| Saturação, matiz | Driver (ADL) | Driver (NvAPI) | Indisponível |
| Brilho, contraste, temperatura | Driver (ADL) | Rampa gama | Rampa gama |
| Gama | Rampa gama | Rampa gama | Rampa gama |

As funções da NvAPI para saturação e matiz não são documentadas pela NVIDIA, então uma atualização de driver pode quebrá-las.

Em um PC com o driver da AMD carregado, um monitor conectado à placa de um terceiro fabricante recebe apenas gama.

## Instalação

Você precisa do Windows 10 64 bits ou mais recente.

1. Baixe `chromagate.exe` na página [Releases](../../releases).
2. Coloque o arquivo em uma pasta com permissão de escrita, como `D:\Apps\ChromaGate`. O app salva as configurações ao lado do `.exe`, então evite `Program Files`.
3. Execute-o.

O `.exe` não tem assinatura digital, então o Windows SmartScreen pode exibir um aviso na primeira vez.

## Primeiros passos

1. Na aba "Meus jogos", clique em "Adicionar jogo" e escolha um programa em execução ou um arquivo `.exe`.
2. Duas predefinições serão criadas: "Normal" e "Brilhante". F8 alterna entre elas.
3. Clique em uma predefinição e mova os controles deslizantes. As mudanças são aplicadas e salvas na hora.

Para desligar a correção de cor, clique em "Desativar cor" no topo ou no menu da bandeja.

Fechar a janela envia o ChromaGate para a bandeja. Para sair, clique com o botão direito no ícone e escolha "Sair".

## Se o Windows rejeitar gama forte

O Windows limita o quanto a rampa gama pode mudar. A aba "Avançado" tem um botão que remove esse limite. Ele pede permissão de administrador, define `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` como `256` e passa a valer após reiniciar.

Para desfazer, exclua esse valor do registro e reinicie o PC.

## Arquivos criados pelo aplicativo

| Arquivo | Conteúdo |
| --- | --- |
| `config.json` | Seus jogos, predefinições e configurações |
| `originals.json` | A cor que cada monitor tinha antes de o ChromaGate alterá-la |
| `config.json.bak`, `originals.json.bak` | Cópia de um arquivo que o app não conseguiu ler |
| `config.before-import-*.json` | Configurações salvas antes de uma importação completa |
| `crash.log` | Detalhes de falhas |

Se o app ou o PC travarem com uma predefinição ativa, abra o ChromaGate e clique em "Desativar cor" para restaurar a cor salva.

## Jogos e anti-cheat

O ChromaGate não injeta código em jogos nem lê a memória deles. Ele altera a cor pelo driver gráfico e pelo Windows. Verifica qual janela está ativa, consulta o Windows pelo nome do arquivo do processo e lê o teclado e o mouse para os atalhos. Para a prévia, captura a janela do programa apenas enquanto o próprio ChromaGate está ativo.

Nenhum fornecedor de anti-cheat aprovou o aplicativo. Verifique as regras do seu jogo e use por sua conta e risco.

## Compilar a partir do código-fonte

Instale [Rust](https://rustup.rs) com as ferramentas MSVC e execute:

```bat
cargo test
cargo build --release
```

O executável é gerado em `target\release\chromagate.exe`. `build.bat` compila e copia para a pasta do projeto.

## Créditos

A interface usa [egui](https://github.com/emilk/egui). Os IDs das funções NVIDIA vêm do [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## Licença

[MIT](LICENSE)
