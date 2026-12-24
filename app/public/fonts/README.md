# The app's fonts

The three families the prototype names (`specs/151-app-control-evolution.md` §15.2 item 2). Each file is the maker's own, taken from its release on 2026-12-24 and not changed. `app/test/fonts.test.ts` compares every file with the hash below.

| Family | Release | Archive | SHA-256 of the archive |
| :-- | :-- | :-- | :-- |
| Space Grotesk | 2.0.0, 2020-10-29 | https://github.com/floriankarsten/space-grotesk/releases/download/2.0.0/SpaceGrotesk-2.0.0.zip | `53b415577d4139248555300710bea0d268c7a5be67b93de53b716a9736cabffd` |
| Inter | v4.1, 2024-11-16 | https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip | `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e` |
| JetBrains Mono | v2.304, 2023-01-14 | https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip | `6f6376c6ed2960ea8a963cd7387ec9d76e3f629125bc33d1fdcd7eb7012f7bbf` |

All three are under the SIL Open Font License 1.1, which allows bundling with any software when the copyright notice and the licence come along (its condition 2). Each folder holds the licence text of its release, the same bytes as in the maker's repository at that tag. None reserves a font name.

| File | From | Bytes | SHA-256 |
| :-- | :-- | --: | :-- |
| `space-grotesk/OFL.txt` | Space Grotesk 2.0.0 | 4495 | `564ce565c371c5e5bbf286006565a7c9aa55a9f56e7ca58d56e05d649dd61a72` |
| `space-grotesk/SpaceGrotesk-Bold.woff2` | Space Grotesk 2.0.0 | 41780 | `06d705cebbab916f0c0fe82b6c6f4cae06aa07fd6f5ee078421206040326ef63` |
| `inter/Inter-Bold.woff2` | Inter 4.1 | 114840 | `fa888127b6da015b65569f0351f3b5c391ad928904951f1c20e9f8462a8d95ea` |
| `inter/Inter-Italic.woff2` | Inter 4.1 | 117700 | `2d078cb3bc8f934740d53b39dd23b0678f2f97477e49ec785dd9d8acd8b96bfc` |
| `inter/Inter-Medium.woff2` | Inter 4.1 | 114348 | `0ff3e94614e1493eb556314fd247ae6c4a85a7783b4cc86be539940cf83f2a48` |
| `inter/Inter-Regular.woff2` | Inter 4.1 | 111268 | `e06f6b1bc553aaea4e4668023ed0ab0a147129c3107f511bc7d03d361b0ae085` |
| `inter/Inter-SemiBold.woff2` | Inter 4.1 | 114812 | `5cb7103e4e605989afebc03d989c79201e54b21b5183db33981f70db9178a301` |
| `inter/LICENSE.txt` | Inter 4.1 | 4380 | `262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a` |
| `jetbrains-mono/JetBrainsMono-Bold.woff2` | JetBrains Mono 2.304 | 94588 | `c503cc5ec5f8b2c7666b7ecda1adf44bd45f2e6579b2eba0fc292150416588a2` |
| `jetbrains-mono/JetBrainsMono-Medium.woff2` | JetBrains Mono 2.304 | 93824 | `086c48dfbea9ddaff1320f7e09399b8e2924e88ce67453721255db3bdbb5a353` |
| `jetbrains-mono/JetBrainsMono-Regular.woff2` | JetBrains Mono 2.304 | 92164 | `a9cb1cd82332b23a47e3a1239d25d13c86d16c4220695e34b243effa999f45f2` |
| `jetbrains-mono/JetBrainsMono-SemiBold.woff2` | JetBrains Mono 2.304 | 94472 | `918edad542a1da608fd2ba8daebaff9ac802309103fe760eed465b8b4e47faf1` |
| `jetbrains-mono/OFL.txt` | JetBrains Mono 2.304 | 4399 | `30f0c136e3c88e422d0791acd97238870f9054a9729bc34cf2ff0d4ed8cac4ad` |

To take a new release: replace the files, this table, and the pictures of the app beside the prototype.
