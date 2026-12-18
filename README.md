# alienkb

<img src="assets/icone.png" width="96" alt="icone do alienkb">

Ferramenta de linha de comando em Rust para controlar a iluminação do **Alienware x17 R1** direto pelo HID, sem depender do Alienware Command Center (AWCC).

Projeto não oficial, sem nenhuma ligação com a Dell ou a Alienware. Use por sua conta e risco. Nenhum comando de firmware é enviado: só os mesmos relatórios HID de iluminação que o próprio AWCC usa.

## Instalar

1. Baixe `alienkb-0.2.0-windows-x64.zip` na página de [Releases](https://github.com/joaosouz4dev/alienkb/releases/latest).
2. Extraia o zip e dê dois cliques em `instalar.cmd`. Não precisa de administrador.

O instalador copia os programas para `%LOCALAPPDATA%\Programs\alienkb` e cria os atalhos **Iluminação Alienware**, **Acender luzes** e **Apagar luzes** na área de trabalho e no menu Iniciar (pasta alienkb). Para remover, use **Desinstalar alienkb** no menu Iniciar.

Se o Windows SmartScreen avisar que o aplicativo não é reconhecido (os executáveis não são assinados), clique em "Mais informações" e depois em "Executar assim mesmo".

## O que controla

O x17 R1 tem duas controladoras de luz:

| Controladora | VID:PID | Coleção HID | O que acende |
|---|---|---|---|
| Teclado Cherry mecânico (ITE/Darfon) | `0D62:CABC` | página `FF89`, usage `CC` | teclado |
| Controladora central AlienFX/ELC | `187C:0550` | página `FF00`, usage `01` | logo da tampa, traseira, ventoinhas, touchpad, botão de ligar (20 LEDs) |

## Compilar

Precisa do Rust com o toolchain MSVC. O protocolo não usa crates externas (só FFI para `hid.dll`, `setupapi.dll` e `kernel32.dll`); a janela usa `eframe`/`egui`.

```powershell
cargo build --release
```

O executável fica em `target\release\alienkb.exe`.

> Se compilar pelo Git Bash, o `link` do Git Bash pode ser usado no lugar do `link.exe` do MSVC e quebrar a compilação. Compile pelo PowerShell.

## Janela (alienkb-gui)

`target\release\alienkb-gui.exe` abre uma janela com:

- botões **Acender** e **Apagar** e brilho geral;
- **teclado:** efeito (Fixo, Respiração, Onda, Onda de duas cores, Pulso, Pulso misto, Night rider, Laser), cores e velocidade;
- **tampa, traseira e ventoinhas:** efeito (Fixo, Respiração, Morph, Pulso), mesma cor do teclado ou cor própria, calibração de tom e botão de ligar na mesma cor.

As escolhas ficam salvas em `%LOCALAPPDATA%\alienkb\config.txt`. A janela e a linha de comando usam o mesmo protocolo (`src/lib.rs`).

## Uso (linha de comando)

```powershell
alienkb apagar                 # apaga teclado + logo, traseira, ventoinhas e botão
alienkb acender [RRGGBB]       # acende tudo no brilho máximo, pinta todas as teclas (inclusive F1, F12, microfone e mudo), deixa a luz de trás fixa e grava a cor do botão de ligar (padrão FF00FF)
alienkb status                 # estado do teclado (respostas CC 93 e CC 94)
alienkb brilho <0-100>         # brilho global do teclado
alienkb brilhoteclas <0-100>   # brilho de todas as teclas
alienkb cor <RRGGBB>           # cor do teclado, ex.: alienkb cor FF00FF
alienkb ligar [RRGGBB]         # efeito de cor fixa + brilho 100 no teclado
alienkb central status         # estado da controladora central
alienkb central dim <0-100>    # escurecimento da central (0 = brilho total, 100 = apagado)
alienkb central cor <RRGGBB> [ids]   # cor direta nos LEDs (padrão: LED 0 = botão de ligar)
alienkb central fixo <RRGGBB> [ids]  # tira a animação (ex.: respiração) e deixa cor fixa (padrão: LEDs 1 a 19)
alienkb tecla <RRGGBB> <índices...>  # cor tecla por tecla (0 = Esc, 1 a 12 = F1 a F12)
```

Exemplo: `alienkb tecla FF00FF 1 12` acende F1 e F12, que o efeito global não alcança.

Se o AWCC estiver aberto, ele pode reaplicar o perfil dele por cima do que o `alienkb` fez.

## Protocolo do teclado (0D62:CABC)

Feature reports de 64 bytes, sempre começando com `CC`. Extraído da `DARFON.Core.dll` do AWCC.

| Comando | Significado |
|---|---|
| `CC 93` | pede o estado (ler com GetFeature) |
| `CC 94` | último valor enviado de cada comando (ler com GetFeature) |
| `CC 8B 01 <0..255>` | brilho global (`0xFE` vira `0xFF`) |
| `CC 88`, `[10]=R [11]=G [12]=B` | cor de fundo |
| `CC 80 ...` | efeito (ver abaixo) |
| `CC 8C 10` | para a iluminação (modo "parado") |
| `CC 83 38 9C <0..254>` | brilho de todas as teclas |
| `CC 8C 02` + blocos `[índice+1, R, G, B]` (até 15) | cor por tecla; confirmar com `CC 8C 13` |
| `CC 76 00` | init |
| `CC 77 <modo>` | modo de macro |
| `CC 79 7B/7C` | cores dos bancos de macro |

Efeito `CC 80 <tipo> <ritmo> 00 00 01 01 01 <ncores-1> R1 G1 B1 R2 G2 B2`. Tipos: 0 fixo, 2 respiração, 3 onda, 4 onda de duas cores, 8 pulso, 9 pulso misto, `0A` night rider, `0B` laser. Ritmo menor = mais rápido.

No AWCC o brilho enviado é `brilho_do_perfil × 255/100 × brilho_global/100`. O brilho global é o nível da tecla **Fn + F7**.

## Protocolo da controladora central (187C:0550)

Relatórios de 34 bytes: envia com `HidD_SetOutputReport` e lê a resposta com `HidD_GetInputReport`. Extraído da classe `AFX_Comm20` do AWCC.

| Pacote | Significado |
|---|---|
| `00 03 20 01` | status |
| `00 03 20 02` | configuração; byte 6 da resposta = número de LEDs |
| `00 03 26 <dim> 00 <n> <ids...>` | nível de escurecimento (0 = nenhum), até 28 LEDs por pacote |
| `00 03 27 R G B 00 <n> <ids...>` | cor direta, até 26 LEDs |
| `00 03 21 00 <tipo> FF FF` | controle de animação: 1 nova, 2 finaliza e salva, 3 finaliza e toca, 4 remove, 5 toca, 6 padrão, 7 inicialização |
| `00 03 22 ...` | animações de energia (botão de ligar) |
| `00 03 23 ...` | série de LEDs da animação |
| `00 03 24 ...` | ações da animação, blocos de 8 bytes: tipo (0 luz, 1 pulso, 2 morph), tempo, modo (`D0` cor, `DC` pulso, `CF` morph), 0, ritmo, R, G, B |

O **LED 0 é o botão de ligar**. A cor dele é controlada pelas animações de estado de energia (91 AC dormindo, 92 AC carregada, 93 AC carregando, 94 bateria dormindo, 95 bateria em uso, 96 bateria fraca), que sobrescrevem qualquer cor direta. Para gravar uma delas (`alienkb central energia <91-96> RRGGBB`), a sequência é: `22 00 04 00 <id>` remove, `22 00 01 00 <id>` inicia, `23` série, `24` cor, `22 00 02 00 <id>` salva e `21 00 05 FF FF` toca. Sem o "remove" e o "toca", a controladora responde `FF` e não grava.

**Calibração de tom:** os LEDs da central puxam para o azul. Para igualar ao teclado, use metade do azul (teclado `FF00FF` = central `FF0080`). O `acender` já faz isso.

## Solução de problemas (o que aprendemos)

**Teclado e luzes apagados, e o AWCC não muda nada.** Verifique o interruptor geral do AlienFX: tabela `Configurations`, linha `AFXHKeyStatus`, no arquivo `%LOCALAPPDATA%\Alienware\Alienware Command Center\FX\FXRepository.db` (SQLite). Se estiver `0`, o AWCC apaga tudo toda vez que inicia. Feche o AWCC, faça backup do arquivo e mude para `1`.

**O brilho cai toda vez que o AWCC abre.** O brilho global (tecla **Fn + F7**) está no mínimo. Aperte Fn + F7 até o brilho máximo.

**O botão de ligar tem uma cor diferente das outras luzes.** No AWCC, abra AlienFX, clique no botão de ligar no desenho do notebook. Abre a área "ENERGIA", com uma cor para cada estado (Totalmente carregado, Carregando, Suspender, na tomada e na bateria). Troque a cor e salve a predefinição.

**As luzes de trás ficam "respirando".** É o efeito Morph do perfil do AWCC. Use `alienkb central fixo RRGGBB`, que remove a animação antes de aplicar a cor. Reabrir o AWCC pode trazer o Morph de volta; para fixar de vez, troque o efeito no AWCC.

**F1 e F12 apagadas.** O efeito global não chega nelas. Use `alienkb tecla RRGGBB 1 12`.

**Reinstalar o AWCC** não resolveu nenhum desses casos sozinho.

## Créditos

A sequência de cor fixa da controladora central e o comando de cor por tecla vieram do [alien-tools](https://github.com/T-Troll/alien-tools), de T-Troll.

## Licença

MIT. Veja [LICENSE](LICENSE).
