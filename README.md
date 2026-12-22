<p align="center">
  <img src="docs/branding/kyot-banner.svg" alt="Kyot — Your terminal. Your rules." width="100%">
</p>

# Kyot

**Your terminal. Your rules.**

Abas independentes, painéis divididos, temas ao vivo e imagens de verdade.
Feito em Rust, com renderização GPU e sem exigir um compositor específico.

**[Downloads](https://github.com/kitsuioky/kyot/releases) · [Temas](THEMES.md) · [Guia completo](REFERENCE.md) · [Contribuir](CONTRIBUTING.md)**

## O que tem

- Abas com shells independentes e splits flexíveis.
- Onze temas, transparência e seleção sem inverter as cores.
- Imagens no terminal com KGP.
- Atalhos configuráveis, ajuste de fonte e recarga de configuração.
- Efeitos visuais opcionais: o terminal não exige blur nem ferramentas do KWin.

## Plataformas

| Sistema | Backend | Situação |
| --- | --- | --- |
| Linux x86_64 / ARM64 | Wayland ou X11; Vulkan / OpenGL | Implementado; consulte os resultados dos testes e builds |

**Esta release é exclusiva para Linux.** Windows e macOS não fazem parte da distribuição.

No Linux, a janela usa a sessão disponível. Para escolher explicitamente:

```bash
KYOT_WINDOW_BACKEND=wayland kyot
KYOT_WINDOW_BACKEND=x11 kyot
```

Nenhum compositor específico é obrigatório. Transparência e blur dependem do
ambiente e podem não estar disponíveis; isso não impede o uso do terminal.
Compilar não equivale a testar todos os computadores.

## KGP: imagens de verdade

KGP é o protocolo de imagens do Kyot. O programa envia a imagem pelo fluxo de
saída do terminal; o Kyot a decodifica e desenha junto ao texto, reservando
espaço para o próximo prompt.

Dentro do Kyot:

```bash
kyot img --demo
kyot img foto.png -w 50% --center
kyot img --clear
```

Não é o protocolo Kitty, Sixel ou iTerm2. Outros programas precisam usar
`kyot img` ou implementar KGP. GIF é estático, sem animação.
[Protocolo e exemplos](REFERENCE.md#images-and-kgp-13).

## Comece

**Ctrl+Shift+T:** nova aba · **Ctrl+Shift+F/G:** dividir ·
**Ctrl+Shift+P:** aparência.

[Arquitetura e validação](docs/PLATFORMS.md) ·
[Comandos e configuração](REFERENCE.md#commands) · [MIT](LICENSE)
