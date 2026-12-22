# Plataformas e módulos

**A distribuição e o CI atuais são somente Linux.** Os módulos experimentais
de outros sistemas permanecem no fonte, mas não têm pacotes nem suporte nesta
release e não bloqueiam sua publicação.

O núcleo de terminal, layout, abas e KGP é compartilhado. Integrações do sistema
ficam separadas:

| Módulo | Responsabilidade |
| --- | --- |
| `src/desktop/linux.rs` | Escolha Wayland/X11 e identidade da janela |
| `src/desktop/mod.rs` | Janela nativa e shell padrão |
| `src/desktop/clipboard.rs` | Clipboard Wayland, X11, macOS e Windows |
| `src/desktop/effects.rs` | Efeitos opcionais, sem pré-requisito de compositor |
| `src/desktop/fonts.rs` | Fontconfig no Linux; descoberta de fontes no macOS/Windows |
| `src/pty/linux.rs` | PTY Linux com leitura agrupada |
| `src/pty/portable.rs` | PTY Unix/ConPTY via portable-pty nos outros sistemas |
| `src/renderer.rs` | GPU: Vulkan/OpenGL, Metal ou DirectX 12 |

O backend Linux é escolhido pelo winit. `KYOT_WINDOW_BACKEND=wayland|x11|auto`
permite seleção explícita. A seleção do clipboard segue o backend real, não
apenas a existência de `DISPLAY`, que também pode existir numa sessão Wayland.

Nenhuma ferramenta de compositor é necessária para abrir a janela. O blur é
opcional. Configuração global do KWin só é alterada mediante
`KYOT_KWIN_GLOBAL_BLUR=1`; o comportamento normal não modifica o compositor.
As preferências pessoais de temas continuam preservadas.

## Limites a validar

- macOS/Windows não são alvos da release Linux.
- Nos outros sistemas, novas abas herdam a pasta inicial; acompanhar a pasta
  atual do shell ainda requer integração específica, ao contrário de `/proc`
  no Linux.
- Configurar o terminal padrão automaticamente continua exclusivo do Linux.
- Não há garantia de blur, GPU, FUSE, compositor ou driver em todo equipamento.
- Teste X11 via Xwayland não é certificação de uma sessão Xorg nativa.

## Documentação de referência

- [winit: janelas e event loop nativos](https://docs.rs/winit/0.29.15/winit/)
- [portable-pty: PTY Unix e ConPTY](https://docs.rs/portable-pty/0.9.0/portable_pty/)
- [wgpu: backends GPU](https://docs.rs/wgpu/0.19.4/wgpu/)
- [fontdb: descoberta de fontes do sistema](https://docs.rs/fontdb/0.23.0/fontdb/)
- [arboard: clipboard nativo](https://docs.rs/arboard/latest/arboard/)
