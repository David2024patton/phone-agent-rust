# Forge logos

The six forge rows in the sign-in list and the Settings Integrations section use the real brand marks instead of placeholder glyphs. Each logo ships as a single-color Android vector glyph in `app-android/res/drawable/`, with one opaque black fill. The app theme tints it at every use site through the color filter in `UiTheme.iconView`, so no logo carries its own brand color in the file.

| Forge | Drawable | Source |
| --- | --- | --- |
| GitHub | `ic_logo_github.xml` | Simple Icons, github.com/simple-icons/simple-icons, `github.svg` |
| GitLab | `ic_logo_gitlab.xml` | Simple Icons, github.com/simple-icons/simple-icons, `gitlab.svg` |
| Forgejo | `ic_logo_forgejo.xml` | Simple Icons, github.com/simple-icons/simple-icons, `forgejo.svg` |
| Bitbucket | `ic_logo_bitbucket.xml` | Simple Icons, github.com/simple-icons/simple-icons, `bitbucket.svg` |
| Azure DevOps | `ic_logo_azuredevops.xml` | devicons/devicon, `azuredevops-original` (128 by 128 viewBox). Simple Icons has no Azure DevOps mark, so this one comes from Devicon instead. |
| SourceHut | `ic_logo_sourcehut.xml` | Simple Icons, github.com/simple-icons/simple-icons, `sourcehut.svg` |

Each vector keeps the source file's path geometry and viewBox size: 24 by 24 for the Simple Icons marks, 128 by 128 for Azure DevOps. All six render at 24dp by 24dp on screen.

One exception in expression, not geometry: the Bitbucket path is re-written with separated arc flags and an evenOdd fill type. The verbatim Simple Icons path packs its arc flags (`0 00-...`), which Android's vector path parser rejects silently, so the glyph rendered as an empty chip on the first 0.26.0 build. The re-written path draws the identical bucket shape, with the inner opening cut by the evenOdd fill instead of path winding. Proven on the emulator in capture 161 (app-captures), where all six marks render.
