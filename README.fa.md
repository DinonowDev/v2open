# V2Open

کلاینت محلی VPN / پروکسی برای **macOS**، **اندروید**، **ویندوز** و **لینوکس**. کانفیگ‌ها، مسیرها، DNS و پشتیبان‌ها روی همین دستگاه می‌مانند مگر خودتان خروجی بگیرید یا همگام‌سازی iCloud (مک) یا پوشهٔ ابری (اندروید) را روشن کنید.

V2Open سرویس VPN نمی‌فروشد و سرورهای کانفیگ شما را اداره نمی‌کند. اپ هسته‌های [sing-box](https://github.com/SagerNet/sing-box) یا [Xray](https://github.com/XTLS/Xray-core) را روی دستگاه شما اجرا می‌کند. همهٔ اپ‌ها از یک هستهٔ Rust استفاده می‌کنند، پس کانفیگ، روتینگ و پشتیبان همه‌جا یکسان کار می‌کند، و اپ ویندوز و لینوکس همان طراحی اپ مک را دارد.

<p align="center">
  <a href="https://github.com/DinonowDev/v2open/releases/latest">
    <img src="docs/screenshots/download-cta-fa.png" alt="دانلود V2Open برای macOS، اندروید، ویندوز و لینوکس — آخرین نسخه در GitHub" width="640">
  </a>
</p>

<p align="center">
  <a href="#macos"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=macOS&style=for-the-badge&color=0891b2&logo=apple&logoColor=white" alt="دانلود برای macOS"></a>
  &nbsp;
  <a href="#اندروید"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Android&style=for-the-badge&color=16a34a&logo=android&logoColor=white" alt="دانلود برای اندروید"></a>
  &nbsp;
  <a href="#ویندوز"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Windows&style=for-the-badge&color=2563eb&logo=windows&logoColor=white" alt="دانلود برای ویندوز"></a>
  &nbsp;
  <a href="#لینوکس"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Linux&style=for-the-badge&color=d97706&logo=linux&logoColor=white" alt="دانلود برای لینوکس"></a>
  &nbsp;
  <a href="https://github.com/DinonowDev/v2open/releases"><img src="https://img.shields.io/github/downloads/DinonowDev/v2open/total?label=دانلودها&style=for-the-badge&color=334155&logo=github" alt="تعداد دانلود"></a>
  &nbsp;
  <a href="#دانلود"><img src="https://img.shields.io/badge/راهنمای%20نصب-↓%20پایین-334155?style=for-the-badge" alt="پرش به راهنمای نصب"></a>
  &nbsp;
  <a href="README.md#download"><img src="https://img.shields.io/badge/English-README-0891b2?style=for-the-badge" alt="English README"></a>
</p>

## دانلود

**[→ دریافت آخرین نسخه (zip مک، APK اندروید، نصب‌کنندهٔ ویندوز، AppImage و deb لینوکس)](https://github.com/DinonowDev/v2open/releases/latest)**

### macOS

1. از [GitHub Releases](https://github.com/DinonowDev/v2open/releases) فایل مناسب مک خود را بگیرید:
   - Apple Silicon: `V2Open-*-macos-arm64.zip`
   - Intel: `V2Open-*-macos-x86_64.zip`
2. از zip خارج کنید و **V2Open.app** را به **Programs** بکشید.
3. بیلد notarize شده عادی باز می‌شود. اگر Gatekeeper گفت توسعه‌دهنده تأیید نشده، آن zip امضا نشده است: یک بار **Right-click → Open**، یا `xattr -cr /Applications/V2Open.app`.

### اندروید

1. از [GitHub Releases](https://github.com/DinonowDev/v2open/releases/latest) فایل APK مناسب گوشی‌تان را بگیرید:
   - بیشتر گوشی‌ها (۶۴ بیتی): `V2Open-*-android-arm64-v8a.apk`
   - گوشی‌های قدیمی ۳۲ بیتی: `V2Open-*-android-armeabi-v7a.apk`
   - اگر مطمئن نیستید: `V2Open-*-android-universal.apk` (روی همهٔ گوشی‌ها، حجم بیشتر)
   - شبیه‌ساز / کروم‌بوک x86: `V2Open-*-android-x86_64.apk`
2. APK را باز کنید و وقتی اندروید پرسید، **نصب برنامه‌های ناشناس** را برای مرورگر یا فایل‌منیجر مجاز کنید.
3. V2Open را باز کنید، کانفیگ وارد کنید، **اتصال** را بزنید و درخواست VPN را تأیید کنید.

نیاز به اندروید ۸ (API 26) یا بالاتر. نسخه‌های بعدی روی همین اپ نصب می‌شوند (کلید امضای یکسان) و خود اپ از GitHub Releases نسخهٔ جدید و APK مناسب گوشی را پیدا می‌کند. سورس و بیلد: [mobile/android/README.md](mobile/android/README.md).

### ویندوز

| | x64 (بیشتر کامپیوترها) | ARM64 (Snapdragon / Copilot+) |
| --- | --- | --- |
| نصب‌کننده | [setup.exe](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-windows-x64-setup.exe) | [setup.exe](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-windows-arm64-setup.exe) |
| MSI (نصب سازمانی) | [.msi](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-windows-x64.msi) | [.msi](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-windows-arm64.msi) |

1. نصب‌کننده را دانلود و اجرا کنید. ویندوز ۱۰ (21H2 به بعد) یا ۱۱؛ WebView2 روی این نسخه‌ها از قبل هست.
2. اگر SmartScreen گفت «Windows protected your PC»، آن بیلد هنوز امضای کد ندارد: **More info → Run anyway**.
3. V2Open را از منوی Start باز کنید، کانفیگ وارد کنید و **اتصال** را بزنید. **پروکسی سیستم** چیز دیگری نمی‌خواهد؛ **تونل VPN** در هر اتصال یک بار دسترسی ادمین می‌خواهد (UAC). با بستن پنجره، V2Open در tray می‌ماند.

### لینوکس

| | x64 | ARM64 |
| --- | --- | --- |
| AppImage (هر توزیعی) | [.AppImage](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-linux-x64.AppImage) | [.AppImage](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-linux-arm64.AppImage) |
| دبیان / اوبونتو | [.deb](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-linux-x64.deb) | [.deb](https://github.com/DinonowDev/v2open/releases/download/v1.10.1/V2Open-1.10.1-linux-arm64.deb) |

- AppImage: `chmod +x V2Open-*.AppImage` و بعد اجرایش کنید.
- دبیان / اوبونتو (اوبونتو 22.04 به بعد، دبیان ۱۲ به بعد): `sudo apt install ./V2Open-*.deb` و بعد V2Open را از منوی برنامه‌ها باز کنید.

پروکسی سیستم روی GNOME و KDE Plasma کار می‌کند؛ تونل VPN در هر اتصال یک بار رمز شما را می‌خواهد (polkit). اپ خودش از GitHub Releases نسخهٔ جدید و فایل مناسب سیستم را پیدا می‌کند. وضعیت و محدودیت‌ها: [desktop/README.md](desktop/README.md).

### نسخهٔ آزمایشی

هر push روی `production` همهٔ پلتفرم‌ها را در [Actions](https://github.com/DinonowDev/v2open/actions) می‌سازد: **`V2Open-macos-arm64`** و **`V2Open-macos-x86_64`** ([CI](https://github.com/DinonowDev/v2open/actions/workflows/ci.yml))، **`V2Open-android`** با چهار APK ([Android](https://github.com/DinonowDev/v2open/actions/workflows/android.yml))، و **`V2Open-windows-x64`**، **`V2Open-windows-arm64`**، **`V2Open-linux-x64`** و **`V2Open-linux-arm64`** ([Desktop](https://github.com/DinonowDev/v2open/actions/workflows/desktop.yml)). artifactها ۱۴ روز می‌مانند و برای دانلود باید وارد GitHub شده باشید.

سند انگلیسی: [README.md](README.md)

| | |
| --- | --- |
| **نسخه فعلی** | `1.10.1` (بیلد `19`) — فایل [`VERSION`](VERSION) |
| **پلتفرم** | macOS ۱۳ به بالا (Apple Silicon و Intel) · اندروید ۸ به بالا (arm64، armv7، x86_64) · ویندوز ۱۰ و ۱۱ و لینوکس (x64 و ARM64) |
| **منبع** | [github.com/DinonowDev/v2open](https://github.com/DinonowDev/v2open) |
| **توسعه‌دهنده** | امیرحسین رضایی |
| **مشارکت** | [CONTRIBUTING.fa.md](CONTRIBUTING.fa.md) · [CONTRIBUTING.md](CONTRIBUTING.md) |
| **مستندات** | [docs/README.md](docs/README.md) · [راهنمای کاربر](docs/user-guide.md) |
| **تاریخچه** | [CHANGELOG.md](CHANGELOG.md) |
| **باگ و انتشار** | [Issues](https://github.com/DinonowDev/v2open/issues) · [Releases](https://github.com/DinonowDev/v2open/releases) |
| **امنیت** | [SECURITY.md](SECURITY.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |

---

## نمونه رابط کاربری

| صفحهٔ اصلی | کانفیگ‌ها |
| --- | --- |
| ![صفحهٔ اصلی — اتصال، آمار، Smart Connect](docs/screenshots/home.png) | ![کانفیگ‌ها — گروه‌ها، اشتراک، پینگ](docs/screenshots/configs.png) |

| تست سرعت | تنظیمات |
| --- | --- |
| ![تست سرعت — گیج و حالت HTTP](docs/screenshots/speed-test.png) | ![تنظیمات — روتینگ، DNS، تونل، پروکسی](docs/screenshots/settings.png) |

### اندروید

| صفحهٔ اصلی | کانفیگ‌ها | تست سرعت | تنظیمات |
| --- | --- | --- | --- |
| ![اندروید — صفحهٔ اصلی](docs/screenshots/android-home.png) | ![اندروید — کانفیگ‌ها](docs/screenshots/android-configs.png) | ![اندروید — تست سرعت](docs/screenshots/android-speed.png) | ![اندروید — تنظیمات](docs/screenshots/android-settings.png) |

### ویندوز و لینوکس

همان طراحی اپ مک، با همان تب‌ها، صفحه‌ها و گزینه‌های ظاهری.

| صفحهٔ اصلی | کانفیگ‌ها | تست سرعت | تنظیمات |
| --- | --- | --- | --- |
| ![ویندوز و لینوکس — صفحهٔ اصلی، متصل](docs/screenshots/desktop-home.png) | ![ویندوز و لینوکس — کانفیگ‌ها](docs/screenshots/desktop-configs.png) | ![ویندوز و لینوکس — تست سرعت](docs/screenshots/desktop-speed.png) | ![ویندوز و لینوکس — تنظیمات](docs/screenshots/desktop-settings.png) |

---

## قابلیت‌ها

- ورود لینک اشتراک (`vless`، `vmess`، `trojan`، `ss`، `ssr`، `hy2`، `hysteria`، `tuic`، `anytls`، `naive`، `wireguard`، `warp`، `vpn`، `ssh`، `socks`، `dnstt`، `masterdns`، `ping`، `chain` و …) از کلیپ‌بورد، QR، فایل یا URL scheme، و همچنین فایل‌های OpenVPN (`.ovpn`)
- گروه اشتراک و به‌روزرسانی زمان‌بندی‌شده
- اتصال به‌صورت تونل VPN سیستمی یا پروکسی SOCKS/HTTP محلی
- روتینگ با پیش‌تنظیم (جهانی، ایران، روسیه، چین) یا ویرایشگر قانون
- پینگ، انتخاب بهترین سرور، Smart Connect و تست سرعت داخل اپ
- محدودیت per-app، kill switch، FakeDNS، mux، fragment TLS، **ECH**، ShadowTLS روی Shadowsocks، **AmneziaWG**، **WARP** داخلی Cloudflare (WARP روی WARP و زنجیره پشت کانفیگ)، **noise UDP در Xray**، Clash API، بالانسر Xray
- پشتیبان محلی، بسته قفل‌شده `.v2box`، همگام‌سازی اختیاری iCloud
- آیکن نوار منو برای اتصال، قطع و عوض کردن سرور، حتی وقتی پنجره بسته است
- بررسی نسخهٔ جدید از GitHub Releases و نصب از داخل اپ
- اندروید: همان کانفیگ‌ها، روتینگ، DNS، WARP، Xray و پشتیبان مک، به‌علاوهٔ VPN per-app، کاشی Quick Settings، ویجت صفحهٔ اصلی، میان‌برهای آیکن، Always-on VPN، اجرا با روشن شدن گوشی و اکشن‌های اتوماسیون (Tasker، MacroDroid)
- ویندوز و لینوکس: همان صفحه‌ها و طراحی مک (خانه، کانفیگ‌ها، سرعت، تنظیمات، ابزارها، روتینگ، DNS، WARP، On Demand، لاگ، عیب‌یابی، پشتیبان)، پروکسی سیستم روی ویندوز، GNOME و KDE، تونل VPN با یک تأیید UAC / polkit در هر اتصال، kill switch، منوی tray، اجرا با ورود به سیستم، اعلان‌ها و به‌روزرسانی از GitHub Releases. وضعیت هر صفحه: [desktop/README.md](desktop/README.md)
- گزینه‌های ظاهری روی همهٔ پلتفرم‌ها: تم روشن، تیره و سیستم، کارت شیشه‌ای، اندازهٔ دکمهٔ اتصال، آیکون برنامه، اسلایدر کلاسیک اتصال و دکمهٔ ثابت اتصال
- ده زبان رابط از جمله فارسی

مسئولیت کانفیگ‌هایی که وارد می‌کنید و رعایت قوانین کشورتان با شماست.

---

## اجرای توسعه

```bash
./dev-macos.sh run          # بیلد دیباگ و باز کردن V2Open-Dev.app
./dev-watch-macos.sh        # ری‌بیلد با هر ذخیره
./build-macos.sh            # باندل انتشار: V2Open.app
```

اندروید:

```bash
cd mobile/android
./build-core.sh && ./build-libbox.sh && ./build-xray.sh   # کتابخانه‌های native (یک بار برای هر نسخهٔ هسته)
./gradlew assembleDebug                                    # app/build/outputs/apk/debug/app-debug.apk
./build-release.sh                                         # APK انتشار برای هر ABI + universal در dist/
```

داده زمان اجرا در `~/Library/Application Support/V2Open/` ذخیره می‌شود.

---

## مشارکت

قبل از پول‌ریکوئست [CONTRIBUTING.fa.md](CONTRIBUTING.fa.md) را بخوانید. خلاصه:

1. از `dev` برنچ بزنید (`feature/`، `fix/`، `docs/` و …).
2. داکیومنت، ترجمه‌ها، تست و `CHANGELOG.md` را در همان PR به‌روز کنید.
3. اگر تغییر برای کاربر دیده می‌شود، نسخه را طبق SemVer بالا ببرید.
4. PR را روی `dev` باز کنید (`fix/*` روی `stage`) و چک‌لیست قالب را پر کنید.

جزئیات کامل: **[CONTRIBUTING.fa.md](CONTRIBUTING.fa.md)**. فهرست اسناد: **[docs/README.md](docs/README.md)** · [user-guide.md](docs/user-guide.md).

---

## آمار دانلود و ستاره‌ها

تعداد دانلود از فایل‌های ریلیز گیت‌هاب و تاریخچهٔ ستاره‌ها از [star-history.com](https://star-history.com/#DinonowDev/v2open&Date) می‌آید.

<p align="center">
<a href="https://github.com/DinonowDev/v2open/releases">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-dark.svg">
    <img src="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-light.svg" alt="دانلود هر ریلیز" width="760">
  </picture>
</a>
</p>

<p align="center">
<a href="https://github.com/DinonowDev/v2open/releases">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-history-dark.svg">
    <img src="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-history-light.svg" alt="مجموع دانلود در طول زمان" width="760">
  </picture>
</a>
</p>

<p align="center">
<a href="https://star-history.com/#DinonowDev/v2open&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=DinonowDev/v2open&type=Date&theme=dark">
    <img src="https://api.star-history.com/svg?repos=DinonowDev/v2open&type=Date" alt="تاریخچهٔ ستاره‌های گیت‌هاب" width="760">
  </picture>
</a>
</p>

<sub>چارت‌های دانلود هر روز (و با هر ریلیز) توسط [`.github/workflows/stats.yml`](.github/workflows/stats.yml) ساخته و در برنچ `stats` نگه داشته می‌شوند؛ عددهای خام در [`history.csv`](https://github.com/DinonowDev/v2open/blob/stats/history.csv).</sub>

---

## حمایت از پروژه

V2Open رایگان و متن‌باز است. اگر برایتان مفید بود، می‌توانید از توسعه حمایت کنید (همان کیف‌پول‌های پروژه‌های [DinonowDev](https://github.com/DinonowDev)، از جمله [LazyDisk](https://github.com/DinonowDev/LazyDisk)):

| شبکه | آدرس |
| --- | --- |
| **TRON (TRC-20)** | `TAcW3UvfPF95Higtyjo133rAAx51Ru8VhB` |
| **Polygon** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |
| **Ethereum** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |
| **Bitcoin** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |

---

## مجوز

کد منبع V2Open تحت **MIT** است: [LICENSE](LICENSE). هسته‌ها، فونت‌ها و فایل‌های geo مجوز خودشان را دارند: [NOTICE](NOTICE).
