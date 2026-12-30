# 7-Zip SFX module

`7zS.sfx` is the GUI self-extracting archive module for installers from the
official 7-Zip 9.20 Extra package.

- Source: https://www.7-zip.org/a/7z920_extra.7z
- Archive SHA256: `d65a1d1a050e4fd7912c18468954f64db824a1e1b621235a153d010beae14757`
- `7zS.sfx` SHA256: `998f55c1b61be2c7e0c5f11673b03c36bd7bb941273fcf956caa1b746c08178f`
- License: GNU LGPL 2.1 or later (see `License.txt`)

The module is only used to build the single-file Windows portable launcher; the
payload itself is created by the 7-Zip CLI installed on the build host.
