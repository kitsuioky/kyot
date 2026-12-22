# Build, teste e publicação — Linux

O workflow `build.yml` publica **somente Linux**. Windows/macOS não fazem parte
da matriz nem bloqueiam a release.

| Alvo | x86_64 | ARM64 |
| --- | --- | --- |
| Debian 13 | `.deb` | `.deb` |
| Fedora | `.rpm` | `.rpm` |
| Arch / Arch Linux ARM | `.pkg.tar.zst` | `.pkg.tar.zst` |
| Flatpak | `.flatpak` | `.flatpak` |
| Código-fonte | `.tar.gz`, `.zip` | Mesmos arquivos |

Não são publicados EXE, DMG, AppImage, pacotes Ubuntu/Debian antigo ou ZIPs de
binários. O nome Ubuntu nos runners é infraestrutura do GitHub, não um alvo:
as compilações rodam em containers Debian/Fedora.

Os quatro jobs nativos executam testes Rust e produzem os pacotes. Os dois jobs
Flatpak usam o executável Debian testado e verificam `--version` no sandbox.
Só então a publicação valida os formatos, verifica checksums, gera os fontes
e publica a release. Releases existentes não são sobrescritas automaticamente.

Arch usa o executável do baseline Debian 13 dentro de um pacote ALPM com
dependências e `.MTREE`; não é compilação dentro de Arch. Arch Linux ARM é
um projeto distinto do Arch Linux oficial.

Os testes gráficos Linux foram executados localmente:

```bash
python3 scripts/test-wayland.py
python3 scripts/test-x11.py
python3 scripts/test-native.py target/release/kyot
```

O teste X11 local usou Xwayland, não uma sessão Xorg nativa. O CI sem desktop
não certifica todos os drivers/compositores. Flatpak ainda requer validação
interativa de janela, clipboard e host shell.

O Flatpak é um terminal de host: solicita arquivos e `org.freedesktop.Flatpak`
para executar o shell via `flatpak-spawn --host`. Não é um shell confinado.
Checksums verificam integridade, não identidade do publicador.

Referências: [arquitetura](PLATFORMS.md),
[Flatpak](https://docs.flatpak.org/en/latest/first-build.html) e
[PKGINFO/ALPM](https://man.archlinux.org/man/PKGINFO.5.en).
