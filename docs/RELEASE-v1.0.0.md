# Kyot — Your terminal. Your rules.

Abas independentes, painéis divididos, onze temas ao vivo e imagens reais com
KGP. Um núcleo em Rust com integrações de sistema separadas em módulos.

## Downloads

| Sistema | x86_64 | ARM64 |
| --- | --- | --- |
| Debian 13 | `.deb` | `.deb` |
| Fedora | `.rpm` | `.rpm` |
| Arch / Arch Linux ARM | `.pkg.tar.zst` | `.pkg.tar.zst` |
| Flatpak | `.flatpak` | `.flatpak` |
| Código-fonte | `.tar.gz` e `.zip`, iguais para todas as arquiteturas | Mesmos arquivos |

Escolha o arquivo do seu sistema. x86_64 também é chamado de amd64; ARM64,
de aarch64. Fonte não contém executável pronto. Não há pacotes Ubuntu,
Debian antigo, AppImage ou ZIPs de binários. Esta release é **somente Linux**;
não há `.exe` ou `.dmg`.

## Janela e efeitos

Linux usa Wayland ou X11, sem exigir um compositor específico:

```bash
KYOT_WINDOW_BACKEND=wayland kyot
KYOT_WINDOW_BACKEND=x11 kyot
```

Sem override, o backend é escolhido pela sessão. O renderer usa Vulkan/OpenGL.
Uma GPU/driver compatível continua necessário.

Blur e transparência são opcionais e variam por ambiente. O funcionamento do
terminal não depende de ferramentas KWin. A configuração global do compositor
não é alterada normalmente; o ajuste legado requer `KYOT_KWIN_GLOBAL_BLUR=1`.

## Instalação

Substitua `ARQUIVO` pelo nome exato baixado.

```bash
# Debian
sudo apt install ./ARQUIVO.deb

# Fedora
sudo dnf install ./ARQUIVO.rpm

# Arch / Arch Linux ARM
sudo pacman -U ./ARQUIVO.pkg.tar.zst

# Flatpak (precisa do remoto Flathub para o runtime)
flatpak install --user ./ARQUIVO.flatpak
flatpak run com.github.kitsuioky.Kyot
```

Os pacotes Arch usam o executável do baseline Debian 13; a disponibilidade das
dependências precisa ser verificada no sistema de destino. Arch Linux ARM é
um projeto distinto do Arch Linux oficial.

O Flatpak executa o shell **no host**. Por isso solicita acesso aos arquivos e
ao serviço `org.freedesktop.Flatpak`; não é um shell confinado ao sandbox.
Esse comportamento é intencional para um terminal de uso geral.

## KGP

KGP é o protocolo de imagens do Kyot. O programa envia os bytes da imagem em
Base64 pelo fluxo do terminal. O Kyot decodifica e desenha a imagem na GPU,
reservando espaço para manter o próximo prompt abaixo dela.

Dentro do Kyot:

```bash
kyot img --demo
kyot img foto.png -w 50% --center
kyot img --clear
```

Não é Kitty, Sixel nem iTerm2: os outros programas precisam emitir KGP ou usar
`kyot img`. PNG, JPEG, WebP, BMP e GIF estático são aceitos. Não há animação GIF,
`cover` ou opacidade individual. A revisão KGP é 1.3 e o prefixo é `KGP1`.

## Atalhos e configuração

**Ctrl+Shift+T:** aba · **Ctrl+Shift+F/G:** split · **Ctrl+Shift+P:** aparência.
No Linux, as configurações ficam em `~/.config/kyot/` ou `XDG_CONFIG_HOME`.
Instalações não devem apagar temas pessoais.

Configurar o terminal padrão automaticamente é opcional, exclusivo de Linux nativo
e só ocorre com consentimento.

## Testes e limites

A publicação é bloqueada se falhar qualquer build ou teste obrigatório Linux.
macOS/Windows não são alvos nem dependências da publicação. O Flatpak passa
por build e `--version` no sandbox; seu comportamento gráfico e acesso ao shell
host ainda exigem validação interativa.

Isso não é uma garantia para todo hardware/driver. Os testes locais Linux
incluem GPU, Wayland e X11 via Xwayland; não certificam uma sessão Xorg nativa.
Veja o resultado do workflow da própria release antes de afirmar validação
em outro sistema.

`SHA256SUMS` permite conferir integridade dos downloads, não a identidade do
publicador. Licença MIT; os fontes incluem documentação e contribuições.
