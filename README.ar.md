<p align="center">
  <img src="docs/images/banner-neon-ar.webp" alt="DVR Launcher" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> &nbsp;&middot;&nbsp; <b>العربية</b>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest/download/DVR-Launcher.exe"><img src="docs/images/buttons/windows-ar.svg" alt="التحميل لويندوز" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25"><img src="docs/images/buttons/macos-ar.svg" alt="التحميل لـ macOS" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25"><img src="docs/images/buttons/linux-ar.svg" alt="التحميل لـ Linux" height="60"></a>
</p>

<p align="center">
  <img src="docs/images/buttons/pill-windows.svg" alt="Windows 10 و 11" height="26">
  <img src="docs/images/buttons/pill-macos.svg" alt="macOS 13 أو أحدث" height="26">
  <img src="docs/images/buttons/pill-linux.svg" alt="Linux: AppImage و deb و rpm" height="26">
  <img src="docs/images/buttons/pill-languages.svg" alt="13 لغة" height="26">
  <a href="LICENSE"><img src="docs/images/buttons/pill-license.svg" alt="الرخصة GPL-3.0" height="26"></a>
</p>

<div dir="rtl">

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest">آخر إصدار</a> &nbsp;|&nbsp;
  <a href="CHANGELOG.md">سجل التغييرات</a> &nbsp;|&nbsp;
  <a href="docs/FALSE-POSITIVES.md">تنبيهات برامج الحماية</a> &nbsp;|&nbsp;
  <a href="https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose">الإبلاغ عن مشكلة</a> &nbsp;|&nbsp;
  <a href="https://discord.gg/dvr">ديسكورد</a>
</p>

DVR Launcher مشغّل لبورتات GTA VI المجتمعية على الكمبيوتر. يثبّت البورتات ويحدّثها من إصداراتها أو من الكود المصدري، ويجهّز المكتبات التي تحتاجها، ويضبط الإعدادات حسب عتاد الجهاز، ويدير المودات، ويحتفظ بنسخ احتياطية موثّقة من حفظات القصة.

</div>

> [!IMPORTANT]
> يعمل DVR Launcher فقط مع نسخة من اللعبة تملكها وتوفّرها بنفسك. لا يتضمن اللعبة أو ملفاتها أو أي محتوى محمي بحقوق النشر، ولا ينزّلها ولا يستضيفها ولا يوزّعها. راجع [LEGAL.md](LEGAL.md).

<div dir="rtl">

## المحتويات

[الصور](#الصور) &middot; [المتطلبات](#المتطلبات) &middot; [التثبيت](#التثبيت) &middot; [التشغيل الأول](#التشغيل-الأول) &middot; [المزايا](#المزايا) &middot; [المودات](#المودات) &middot; [البناء من المصدر](#البناء-من-المصدر) &middot; [مجلدات البيانات](#مجلدات-البيانات) &middot; [الدعم](#الدعم) &middot; [الشكر](#الشكر) &middot; [الرخصة](#الرخصة)

## الصور

<p align="center">
  <img src="docs/images/home-ar.webp" alt="الرئيسية" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/progress-ar.webp" alt="التقدّم والنسخ الاحتياطية"></td>
    <td width="50%"><img src="docs/images/mods-ar.webp" alt="المودات، قسم الأونلاين"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/ports-ar.webp" alt="البورتات"></td>
    <td width="50%"><img src="docs/images/runtime-ar.png" alt="المكتبات المطلوبة"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/pc-ar.webp" alt="جهازي"></td>
    <td width="50%"><img src="docs/images/settings-ar.webp" alt="الإعدادات"></td>
  </tr>
</table>

## المتطلبات

| | الحد الأدنى | المستحسن |
|---|---|---|
| النظام | Windows 10 بنظام 64 بت | Windows 11 24H2 |
| المعالج | Intel Core i7-6700 أو AMD Ryzen 5 1600 (يدعم AVX2) | 8 أنوية أو أكثر |
| كرت الشاشة | NVIDIA GeForce RTX 2060 أو AMD Radeon RX 6000 | RTX 4060 أو أقوى، بذاكرة فيديو 8 جيجابايت |
| الذاكرة | 16 جيجابايت | 32 جيجابايت |
| التخزين | SSD بمساحة تكفي اللعبة والبورتات | NVMe SSD |

يعمل المشغّل أيضًا على macOS 13 أو أحدث، وعلى توزيعات Linux بنظام 64 بت مع WebKitGTK 4.1. البورتات برامج ويندوز، وتعمل على macOS عبر CrossOver أو Game Porting Toolkit، وعلى Linux عبر Proton.

## التثبيت

| النظام | الملف | ملاحظات |
|---|---|---|
| Windows 10 / 11 (x64) | `DVR-Launcher.exe` | نسخة محمولة تحدّث نفسها. |
| Windows 10 / 11 (x64) | `DVR-Launcher_<version>_x64-setup.exe` | مثبّت مع اختصار في قائمة ابدأ. |
| macOS 13 أو أحدث | `DVR-Launcher_<version>_universal.dmg` | Apple silicon و Intel. راجع [docs/MACOS.md](docs/MACOS.md). |
| Linux (x64) | `.AppImage` و `.deb` و `.rpm` | يتطلب WebKitGTK 4.1. |

الملفات في [صفحة الإصدارات](https://github.com/godfathermurphy/DVR-Launcher/releases/latest). كل إصدار يذكر قيمة SHA-256 لكل ملف، والمحدّث المدمج يتحقق منها قبل استبدال البرنامج.

نسخ ويندوز غير موقّعة رقميًا، لذلك قد يظهر تحذير SmartScreen أو برنامج الحماية في أول تشغيل. راجع [docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md).

## التشغيل الأول

1. شغّل DVR Launcher واختر اللغة.
2. يقرأ الإعداد عتاد الجهاز، ويفحص المكتبات المطلوبة، ويحدد مجلد اللعبة.
3. اختر بورتًا ثم **تثبيت**. تُعرض المكتبات الناقصة قبل التثبيت.
4. اختر **تشغيل**.

## المزايا

### البورتات
- قائمة البورتات مع المطوّر والنجوم ومعدل الإطارات المقاس والمشاكل المعروفة، بما فيها البورتات المستضافة خارج GitHub.
- يُختار القرص لكل بورت قبل تركيبه مع عرض المساحة الفاضية في كل قرص. والبورت المثبّت ينتقل لقرص آخر مع شيدراته ونسخه القديمة، وتبقى موداته وإعداداته شغّالة.
- تعريف نفيديا يحتفظ بنسخة ثانية من الشيدرات على قرص ويندوز. DVR ينقل منها كاش البورتات اللي تختارها بس، وما يلمس كاش باقي ألعابك.
- التثبيت من ملف الإصدار الجاهز عند توفّره، وإلا من الكود المصدري.
- إشعارات بالتحديثات مع قائمة التغييرات. لا تُطبَّق التحديثات تلقائيًا، وتُحفظ النسخة السابقة للرجوع إليها.
- تُحدَّث النسخ الجاهزة بفكّها في مجلد منفصل، ولا تحل محل القديمة إلا بعد اكتمال الفك. تُنقل إعدادات اللاعب وحفظاته وملفات المودات، ويُرفض التحديث أثناء تشغيل اللعبة.
- عرض تقدّم تجهيز الشيدرات والـ pipelines مع العدد والوقت المتبقي.
- ماندي يشتغل من DVR Launcher مباشرة ومعه حوالي 150 إعداد من إعداداته، بدون لانشره.
- اختبار أداء لبورتات عائلة LARP: الكاميرا تمشي نفس الطريق كل مرة، وتقدر تقارن إعدادين أو ثلاثة بالمتوسط وأدنى 5% وأدنى 1%.
- استيراد البورتات والإعدادات والأزرار وخيارات التشغيل والمودات و ReShade والصور والحفظات من LarpCity و VODKA و Tequila و Whiskey و Americas Launcher و XSEmu و VILauncher و Mandyhub. ويمكن نقل كاش الشيدرات الذي بناه مشغّل آخر أو نسخه بعد التأكيد.

### الإعدادات حسب الجهاز
- لبورتات LarpCity و VODKA، يُختار نوع الجهاز (Series S أو X) والتكبير ووضعه وتوليد الإطارات ودقة الخامات وكثافة الزحام والمرور حسب كرت الشاشة وذاكرته والرام والمعالج قبل كل تشغيل.
- تُقرأ قائمة الإعدادات من كود كل بورت. الإعدادات المعدّلة يدويًا تبقى كما هي، ويمكن إيقاف الميزة.
- رصد انخفاض معدل الإطارات المستمر بسبب امتلاء ذاكرة الفيديو وعرضه داخل اللعبة، مع إعدادات أخف في التشغيل التالي.
- لا يُقترح تحديث التعريف إلا عند وجود خلل معروف يطابق كرت الشاشة ويظهر في سجل البورت.

### المكتبات
- فحص Direct3D 12 و Microsoft Visual C++ Redistributable و Direct3D 12 Agility SDK و .NET 8 و DirectX و Git و Rust وأدوات بناء C++، مع التثبيت بضغطة واحدة.
- مكتبات التكبير وتوليد الإطارات: NVIDIA Streamline و DLSS 310.9.16 (مع Ray Reconstruction و INT8 لكروت RTX 20 و 30) و AMD FidelityFX 2.4.0 و Intel XeSS 3.0.2 و SDL3.
- تُنزَّل الملفات من إصدارات مصنّعيها ولا تُحفظ إلا إذا طابقت قيمة SHA-256. مثبّتات Microsoft لا تعمل إلا بتوقيع Microsoft صالح.

### النسخ الاحتياطية للحفظ
- نسخ احتياطية موثّقة قبل كل تحديث وإرجاع وإزالة، وقبل كل جلسة لعب وبعدها. البورت الذي ليس له نسخة يحصل على أول نسخة عند تشغيل المشغّل.
- تظهر النسخ الفاشلة في صفحة التقدّم ويمكن إعادتها. وقبل تغيير البيلد، توقف النسخة الفاشلة التغيير ما لم يؤكده اللاعب.
- استرجاع النسخ من صفحة التقدّم، ومجلد حفظ مشترك اختياري لعدة بورتات.
- استيراد الحفظات من بورتات ومشغّلات أخرى، مع نسخة احتياطية قبل ذلك.

### التحكم
- إعداد أزرار كيبورد وماوس بأسلوب GTA V لكل بورت معروف ملف أزراره. لا تُستبدل الأزرار الحالية، وتُحفظ آخر خمس نسخ.

### فحوصات الجهاز
- عرض العتاد والتوافق مع كل بورت.
- فحوصات الجاهزية: إصدار تعريف NVIDIA أو AMD أو Intel، وجدولة كرت الشاشة المسرّعة بالعتاد، وبرامج تغيير أزرار اليد، والبرامج التي تعمل فوق اللعبة وتعطّل توليد الإطارات.

### الواجهة
- 13 لغة: الإنجليزية والعربية والألمانية والإسبانية والفارسية والفرنسية والمجرية والبولندية والبرتغالية البرازيلية والروسية والتركية والصينية المبسطة والتقليدية.
- سمات ألوان، وعرض اختياري للنشاط على ديسكورد، وملاحظات الإصدار داخل المشغّل.
- تحديث ذاتي على ويندوز و macOS مع التحقق من SHA-256.

## المودات

تُثبَّت المودات المدعومة في المجلد الذي يقرأ منه كل بورت، ويمكن تحديثها أو إزالتها من المشغّل.

| المود | LarpCity و CNF و AMD | Vodka | VIctory و FoxHound | Darner | التثبيت |
|---|:-:|:-:|:-:|:-:|---|
| [Kerosene](https://github.com/ACDevkit/Kerosene) | نعم | نعم | نعم | نعم | من المشغّل، مع فحص SHA-256 |
| [WorldSmith Trainer VI](https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI) | نعم | نعم | نعم | نعم | من المشغّل |
| [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod) | نعم | نعم | | نعم | من المشغّل |
| [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA) | نعم | نعم | نعم | نعم | من المشغّل، مع فحص SHA-256 |
| [VISE](https://github.com/letilav0/VISE) | نعم | | | | من المشغّل، مع فحص SHA-256 |
| [Modmee Character Editor](https://github.com/Modmee/modmee-character-editor) | نعم | | | | من المشغّل، ويتطلب VISE |
| [LARP Trainer](https://github.com/Yoshi-233/larp-trainer) | نعم | | | | يُنزَّل ويُفتح من المشغّل |
| [Controller Icons](https://github.com/thyaguster/gta-vi-controller-icons-mod) | نعم | | | نعم | يُنزَّل ويُفتح من المشغّل |
| [GTA6-Arabic](https://github.com/Tetn5/GTA6-Arabic) و [Muarrab](https://muarrab.com/patches/grand-theft-auto-vi/) | | | | | من صفحات مطوّريها |
| [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) و [hdr-larp](https://github.com/sov87/hdr-larp) | | | | | من صفحات مطوّريها |

تعرض مكتبة المودات أيضًا مودات من PortWatch و VIper وفهارس أخرى، و383 منها بوصف عربي. عناصر المكتبة تفتح على صفحات مطوّريها ولا تُثبَّت تلقائيًا.

يعرض قسم الأونلاين مشاريع اللعب الجماعي مع حالتها الحالية: SixM (سيرفرات أونلاين على LarpCity و VODKA)، و Kerosene Multi (غرف خاصة، ألفا)، و Vice Link (بيتا)، و 4 Players Co-op (حتى أربعة لاعبين على جهاز واحد)، مع خطوات الإعداد لكل منها. يُثبَّت SixM و Kerosene Multi من بطاقتيهما، بمود أونلاين واحد لكل بورت، أما Vice Link و 4 Players Co-op فتفتح صفحاتها.

المودات برامج من أطراف أخرى وتعمل داخل اللعبة بصلاحيات حسابك. ينزّلها DVR Launcher من إصدارات مطوّريها ولا يعيد توزيعها. المودات المصممة للغش في اللعب الجماعي غير مدرجة.

## البناء من المصدر

المتطلبات: [Node.js](https://nodejs.org) 22 أو أحدث، و [pnpm](https://pnpm.io)، و [Rust](https://rustup.rs) (stable)، و[متطلبات Tauri](https://v2.tauri.app/start/prerequisites/) لنظامك.

```sh
pnpm install
pnpm tauri dev
```

```sh
pnpm tauri build
```

الفحوصات:

```sh
pnpm typecheck
pnpm i18n:check
node scripts/ci.mjs --only typecheck,vite,test
```

تُبنى إصدارات ويندوز عبر [GitHub Actions](.github/workflows/build.yml) عند رفع وسم `v*`. آخر ملفات macOS و Linux في [0.1.25](https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25). التفاصيل في [docs/DEVELOPER.md](docs/DEVELOPER.md).

## مجلدات البيانات

| المجلد | المحتوى |
|---|---|
| `%LOCALAPPDATA%\DVR Launcher` (ويندوز)، `~/Library/Application Support/DVR Launcher` (macOS)، `~/.local/share/DVR Launcher` (Linux) | البورتات وكاش الشيدرات والحفظات والنسخ الاحتياطية والسجلات والمكتبات والمودات المثبّتة |
| مجلد `DVR Launcher` في القرص المختار للبورت | البورت مع سورسه ونسخه القديمة وكاش شيدراته |
| `%APPDATA%\DVR Launcher\settings.json` (ويندوز) | الإعدادات |

## الدعم

- الأسئلة والمساعدة: [ديسكورد](https://discord.gg/dvr)
- مشاكل المشغّل: [GitHub issues](https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose)

## الشكر

يطوّر DVR Launcher فريق DVR (Drunk Vibes)، ويعتمد على عمل:

- [VILauncher](https://github.com/dazacode/vilauncher) من dazacode: أساس المشغّل، برخصة GPL-3.0.
- [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) من Zettrox والمساهمين فيه، والذي تفرّع منه VILauncher.
- [AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher): أساس فحوصات المكتبات ومثبّت المودات.
- [VODKA](https://git.gtahub.st/skuza/vodka): ملفات المكتبات وإصداراتها المعتمدة، وفحوصات الجاهزية، وقائمة الإعدادات.
- [dlss-unlocked](https://github.com/ShyVortex/dlss-unlocked) من ShyVortex و[openNR](https://github.com/clshortfuse/openNR) من clshortfuse: ملفات DLSS 5 (العرض العصبي)، ببصماتها المعتمدة مثل ما يعتمدها VODKA.
- [PortWatch VI](https://github.com/4lwayz/portwatch-vi): المتتبع العام الذي اختيرت منه قائمة المودات.
- [Ignition](https://github.com/zro-zro-zro-zro/Ignition): إعدادات ReShade الجاهزة.
- [Mandy](https://git.getmandy.ch/Mandy/Mandy) من ProjectLeonida: قائمة إعداداته وأنماط الصورة وفحوصات الجهاز، برخصة GPL-3.0.
- [VIrage](https://github.com/VIrage-bench/VIrage): اختبار الأداء، برخصة GPL-3.0.
- مطوّرو كل البورتات والمودات المدرجة في المشغّل.

## الرخصة

DVR Launcher برنامج حر برخصة [GNU General Public License v3.0](LICENSE) أو أحدث. أي نسخة تُوزَّع يجب أن تبقى تحت GPL وأن تتضمن الكود المصدري وأن تحتفظ بالشكر أعلاه.

DVR Launcher غير تابع لـ Rockstar Games أو Take-Two Interactive ولا معتمد منهما ولا مرتبط بهما. أسماء الألعاب وعلاماتها ملك لأصحابها.

</div>
