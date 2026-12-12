<p align="center">
  <img src="docs/images/banner.svg" alt="DVR Launcher: كل بورتات GTA VI للكمبيوتر في لانشر واحد" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> &nbsp;&middot;&nbsp; <b>العربية</b>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest/download/DVR-Launcher.exe"><img src="docs/images/buttons/windows-ar.svg" alt="حمّل لويندوز" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><img src="docs/images/buttons/macos-ar.svg" alt="حمّل لماك" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><img src="docs/images/buttons/linux-ar.svg" alt="حمّل للينكس" height="60"></a>
</p>

<p align="center">
  <a href="https://discord.gg/dvr"><img src="docs/images/buttons/discord-ar.svg" alt="انضم لنا على ديسكورد" height="60"></a>
  <a href="#البناء-من-الكود"><img src="docs/images/buttons/source-ar.svg" alt="اقرأ الكود المصدري" height="60"></a>
</p>

<p align="center">
  <img src="docs/images/buttons/pill-windows.svg" alt="Windows 10 و 11" height="26">
  <img src="docs/images/buttons/pill-macos.svg" alt="macOS 13 أو أحدث" height="26">
  <img src="docs/images/buttons/pill-linux.svg" alt="Linux: AppImage و deb و rpm" height="26">
  <img src="docs/images/buttons/pill-languages.svg" alt="الإنجليزية والعربية" height="26">
  <a href="LICENSE"><img src="docs/images/buttons/pill-license.svg" alt="الرخصة GPL-3.0" height="26"></a>
</p>

<div dir="rtl">

<p align="center">
  DVR Launcher يلقى بورتات GTA VI المجتمعية للكمبيوتر ويركّبها ويحدّثها ويشغّلها، ويحفظ تقدّمك في القصة لما تبدّل بين البورتات، ويركّب المودات اللي يدعمها كل بورت، ويضبط كل بورت على جهازك، ويجهّز كل اللي يحتاجه الويندوز عشان تشتغل.
</p>

</div>

> [!IMPORTANT]
> DVR Launcher يشتغل بس مع نسخة من اللعبة تملكها وتوفّرها بنفسك. ما يحتوي ولا يحمّل ولا يستضيف ولا يوزّع اللعبة ولا ملفاتها ولا أي محتوى محمي بحقوق النشر. شوف [LEGAL.md](LEGAL.md).

<div dir="rtl">

<p align="center">
  <a href="#صور-من-اللانشر">الصور</a> &middot;
  <a href="#التحميل">التحميل</a> &middot;
  <a href="#المميزات">المميزات</a> &middot;
  <a href="#أفضل-إعدادات-لجهازك">أفضل الإعدادات</a> &middot;
  <a href="#المودات">المودات</a> &middot;
  <a href="#المتطلبات">المتطلبات</a> &middot;
  <a href="#المجتمع">المجتمع</a> &middot;
  <a href="#الشكر">الشكر</a> &middot;
  <a href="#الرخصة">الرخصة</a>
</p>

---

## صور من اللانشر

<p align="center">
  <img src="docs/images/home-ar.png" alt="الرئيسية: البورت اللي تلعبه مع صورته وأرقامه وزر اللعب" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/ports-ar.png" alt="البورتات: كل بورت مع صورته والكروت المصمم لها"></td>
    <td width="50%"><img src="docs/images/runtime-ar.png" alt="المتطلبات: اللي تحتاجه البورتات، تنفحص وتتركّب"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/mods-ar.png" alt="مركز المودات: ركّب المودات على البورت اللي تلعبه"></td>
    <td width="50%"><img src="docs/images/pc-ar.png" alt="جهازي: العتاد وفحوصات الجاهزية وحكم لكل بورت"></td>
  </tr>
</table>

## التحميل

| النظام | الملف | ملاحظات |
|---|---|---|
| Windows 10 / 11 (x64) | `DVR-Launcher.exe` | برنامج واحد بدون تثبيت، ويحدّث نفسه. |
| Windows 10 / 11 (x64) | `DVR-Launcher_<version>_x64-setup.exe` | مثبّت مع اختصار في قائمة ابدأ. |
| macOS 13 أو أحدث | `DVR-Launcher_<version>_universal.dmg` | Apple silicon و Intel. اسحبه لمجلد Applications. شوف [docs/MACOS.md](docs/MACOS.md). |
| Linux (x64) | `.AppImage` و `.deb` و `.rpm` | Debian و Ubuntu و Mint و Fedora و Arch وأغلب الأنظمة اللي فيها WebKitGTK 4.1. |

كل الملفات في [صفحة الإصدارات](https://github.com/godfathermurphy/DVR-Launcher/releases/latest). كل إصدار فيه بصمة SHA-256 لكل ملف، واللانشر يتأكد منها قبل ما يحدّث نفسه.

بعض برامج الحماية في الويندوز تنبّه على البرامج الجديدة غير الموقّعة. شوف [docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md).

## المميزات

### البورتات
- **قائمة مباشرة.** كل بورت معروف للكمبيوتر مع صاحبه ونجومه وعدد الإطارات المقاس، وش يشتغل ووش ما يشتغل، حتى البورتات اللي انتقلت من GitHub مثل Mandy.
- **مناسب لجهازك.** كل بورت يعرض الكروت المصمم لها، NVIDIA أو AMD أو Intel، بشعاراتها.
- **تركيب ولعب بضغطة.** البورتات تتحمّل أو تنبني من الكود وتبقى جاهزة للعب.
- **تجهيز الشيدرات قدّامك.** وقت ما البورت يترجم الشيدرات ويبني الـ pipelines، زر اللعب يعرض العدد وشريط التقدّم والوقت الباقي، مع تنبيه تخلّي اللعبة مفتوحة في أول تشغيل.
- **التحديثات بكيفك.** أي نسخة جديدة تنعرض لك أول ما تنزل، مع قائمة التغييرات وحكم واضح: ترتيب بس، أو إصلاحات وسرعة، أو مميزات جديدة. ما يتحدّث شي من نفسه، والنسخة السابقة تنحفظ عشان ترجع لها.

### أفضل إعدادات لجهازك
- قبل كل تشغيل لبورتات Vodka و LarpCity، DVR يختار نوع الجهاز والأبسكيلر ووضعه وتوليد الإطارات وتفاصيل التكستشرات وكثافة الناس والسيارات، حسب كرت الشاشة وذاكرته والرام والمعالج.
- كل إعداد يقدّمه البورت ينعرض، مقروء من كود البورت نفسه، فأي إعداد جديد يطلع نفس اليوم اللي ينضاف فيه.
- أي إعداد تغيّره بيدك، هنا أو من منيو اللعبة، يبقى على اختيارك. والميزة كلها تنطفي بزر واحد.

### المتطلبات (Runtime)
- يفحص اللي تحتاجه البورتات على جهازك: Direct3D 12 و Microsoft Visual C++ و Direct3D 12 Agility SDK و .NET 8 و DirectX و Git و Rust وأدوات بناء C++.
- ملفات التكبير وتوليد الإطارات لكل الكروت: NVIDIA Streamline، و DLSS 310.9.16 مع Ray Reconstruction ومسرّع INT8 لكروت RTX 20 و30، و AMD FidelityFX 2.4.0، و Intel XeSS 3.0.2، و SDL3 لليد. اللي تناسب كرتك تنصح فيها.
- يركّب الناقص بضغطة قبل ما يتركّب البورت. كل ملف من إصدار صانعه الرسمي، وما ينحفظ إلا إذا بصمة SHA-256 طابقت، ومثبّتات مايكروسوفت ما تشتغل إلا إذا الويندوز أكّد توقيع مايكروسوفت.

### تقدّمك في القصة
- مجلد حفظ واحد لكل البورتات: بدّل البورت وكمّل نفس القصة.
- انقل تقدّمك من بورت ثاني أو لانشر ثاني، ودايماً تنسوى نسخة احتياطية قبلها.
- نسخ احتياطية واسترجاع وحماية للحفظ.

### جهازك
- المعالج وكرت الشاشة وذاكرته والرام مع شعارات صانعيها، وميزات الرسوميات اللي تحتاجها البورتات، وحكم لكل بورت.
- فحوصات الجاهزية للعب: إصدار تعريف إنفيديا، وجدولة كرت الشاشة بالعتاد، وبرامج تغيير أزرار اليد، والبرامج اللي تطلع فوق اللعبة وتخرّب توليد الإطارات.

### الشكل واللغة
- ١٨ ثيم ألوان تنطبق فوراً.
- الإنجليزية والعربية، من اليمين لليسار، بخط مصمم للعربي.
- جولة ترحيبية في أول تشغيل، وملاحظات الإصدار داخل اللانشر.
- اللانشر يحدّث نفسه في الويندوز والماك بعد ما يتأكد من بصمة SHA-256 للتحميل.

## المودات

مركز المودات يركّب المودات على البورت اللي تلعبه، في نفس المجلد اللي البورت يقرا منه، مع التحديث والحذف. كل مود يعرض البورتات اللي يدعمها صاحبه.

| المود | LarpCity و CNF و AMD | Vodka | VIctory و FoxHound | Darner | التركيب |
|---|:-:|:-:|:-:|:-:|---|
| [Kerosene](https://github.com/ACDevkit/Kerosene) | نعم | نعم | نعم | نعم | من داخل اللانشر، مع فحص SHA-256 |
| [WorldSmith Trainer VI](https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI) | نعم | نعم | نعم | نعم | من داخل اللانشر |
| [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod) | نعم | نعم | | نعم | من داخل اللانشر |
| [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA) | نعم | نعم | نعم | نعم | من داخل اللانشر، مع فحص SHA-256 |
| [VISE](https://github.com/letilav0/VISE) | نعم | | | | من داخل اللانشر، مع فحص SHA-256 |
| [Modmee Character Editor](https://github.com/Modmee/modmee-character-editor) | نعم | | | | من داخل اللانشر، ويحتاج VISE |
| [LARP Trainer](https://github.com/Yoshi-233/larp-trainer) | نعم | | | | يتحمّل وينفتح من اللانشر |
| [Controller Icons](https://github.com/thyaguster/gta-vi-controller-icons-mod) | نعم | | | نعم | يتحمّل وينفتح من اللانشر |
| [GTA6-Arabic](https://github.com/Tetn5/GTA6-Arabic) و [Muarrab](https://muarrab.com/patches/grand-theft-auto-vi/) | | | | | من صفحات أصحابها |
| [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) و [hdr-larp](https://github.com/sov87/hdr-larp) | | | | | من صفحات أصحابها |

المودات من صنع أصحابها وتشتغل داخل اللعبة بصلاحيات حسابك. DVR Launcher يحمّلها من إصدارات أصحابها نفسهم وما يعيد رفعها أبداً. للقصة بس: ما فيه مودات غش للأونلاين.

## المتطلبات

| | الحد الأدنى | المنصوح فيه |
|---|---|---|
| النظام | Windows 10 64-bit | Windows 11 24H2 |
| المعالج | Intel Core i7-6700 أو AMD Ryzen 5 1600 (AVX2) | ٨ أنوية أو أكثر |
| كرت الشاشة | NVIDIA GeForce RTX 2060 أو AMD Radeon RX 6000 | RTX 4060 أو أقوى، بذاكرة ٨ جيجا |
| الرام | ١٦ جيجا | ٣٢ جيجا |
| التخزين | SSD فيه مساحة للعبة والبورتات | NVMe SSD |

اللانشر يشتغل مباشرة على macOS 13 أو أحدث وعلى لينكس 64-bit فيه WebKitGTK 4.1. البورتات برامج ويندوز: في الماك تشتغل عن طريق CrossOver أو Game Porting Toolkit، وفي لينكس عن طريق Proton، واللانشر يلقاهم على جهازك.

## أول تشغيل

1. حمّل DVR Launcher وافتحه.
2. اختر لغتك وكمّل الجولة الترحيبية: يقرا جهازك ويفحص المتطلبات ويلقى ملفات اللعبة.
3. اختر بورت واضغط **ركّب**. أي شي ناقص يحتاجه البورت ينعرض عليك قبل.
4. اضغط **العب**.

## البناء من الكود

تحتاج: [Node.js](https://nodejs.org) 22 أو أحدث، و [pnpm](https://pnpm.io)، و [Rust](https://rustup.rs) (stable)، و [متطلبات Tauri](https://v2.tauri.app/start/prerequisites/) لنظامك.

</div>

```sh
pnpm install
pnpm tauri dev
```

```sh
pnpm tauri build
```

```sh
pnpm typecheck
pnpm i18n:check
node scripts/ci.mjs --only typecheck,vite,test
```

<div dir="rtl">

الإصدارات تنبني لويندوز وماك ولينكس عن طريق [GitHub Actions](.github/workflows/build.yml) لما ينرفع tag يبدأ بـ `v`.

## مجلدات البيانات

| المجلد | وش فيه |
|---|---|
| `%LOCALAPPDATA%\DVR Launcher` (ويندوز)، `~/Library/Application Support/DVR Launcher` (ماك)، `~/.local/share/DVR Launcher` (لينكس) | البورتات وكاش الشيدرات والحفظ والنسخ الاحتياطية والسجلات والمتطلبات والمودات المركّبة |
| `%APPDATA%\DVR Launcher\settings.json` (ويندوز) | الإعدادات |

## المجتمع

الأسئلة والمساعدة والأخبار في سيرفر DVR على ديسكورد.

<p align="center">
  <a href="https://discord.gg/dvr"><img src="docs/images/buttons/discord-ar.svg" alt="انضم لنا على ديسكورد" height="60"></a>
</p>

مشاكل اللانشر نفسه تنرفع في [GitHub issues](https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose).

## الشكر

DVR Launcher من صنع DVR (Drunk Vibes)، ومبني على شغل غيرنا:

- [VILauncher](https://github.com/dazacode/vilauncher) من dazacode: أساس اللانشر، برخصة GPL-3.0.
- [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) من Zettrox والمساهمين فيه، واللي VILauncher فورك منه.
- [AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher): أفكار فحص المتطلبات ومركّب المودات.
- [VODKA](https://github.com/skuza-oss/vodka): ملفات المتطلبات وبصماتها اللي يستخدمها لانشره، وفحوصات الجاهزية، وقائمة الإعدادات اللي يقراها DVR.
- [PortWatch VI](https://github.com/4lwayz/portwatch-vi): المتتبع العام اللي انختارت منه قائمة المودات.
- [Ignition](https://github.com/zro-zro-zro-zro/Ignition): إعدادات ReShade الجاهزة.
- أصحاب كل بورت ومود موجود في اللانشر.

## الرخصة

DVR Launcher برنامج حر برخصة [GNU General Public License v3.0](LICENSE) أو أحدث. تقدر تستخدمه وتعدّله وتشاركه حسب الرخصة، وأي نسخة توزّعها لازم تبقى تحت GPL، وفيها الكود المصدري، وتحتفظ بالشكر اللي فوق.

DVR Launcher ما له علاقة ولا تأييد ولا ارتباط بـ Rockstar Games أو Take-Two Interactive. أسماء الألعاب وعلاماتها لأصحابها.

</div>
