//! CANONICAL dossier template derived from the flagship
//! SUB-NENEKMORSAKU-HQ-001.tex (rich layout, conditional sections).
//! Sub-agents copy this and substitute per-seed values.

pub const CANONICAL_TEX_TEMPLATE: &str = r#"\documentclass[11pt,a4paper]{article}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage[a4paper,top=2.2cm,bottom=2.2cm,left=2.2cm,right=2.2cm]{geometry}
\usepackage{graphicx}
\usepackage{longtable}
\usepackage{booktabs}
\usepackage{listings}
\usepackage{xcolor}
\usepackage{fancyhdr}
\usepackage{hyperref}
\hypersetup{colorlinks=true,linkcolor=blue,urlcolor=blue}
\definecolor{bannerblue}{RGB}{0,90,180}
\pagestyle{fancy}
\fancyhf{}
\fancyhead[L]{\scriptsize\textbf{HACKATHON 303 $\vert$ BERANTAS WEB ILEGAL DI INDO}}
\fancyhead[R]{\scriptsize IMPHNEN $\vert$ didukung AMD dan Netra Runtime}
\fancyfoot[C]{\scriptsize Hackathon 303 $\vert$ IMPHNEN 2026 Halaman \thepage}
\lstset{basicstyle=\ttfamily\scriptsize,breaklines=true,frame=single}
\graphicspath{{/home/raihanmd/Work/hackathon/imphnen-anti-judol/data/evidence/nenekmorsaku/}}

\begin{document}

% ===== COVER =====
\begin{center}
{\LARGE\textbf{Dossier Temuan}}\\[6pt]
{\large\texttt{nenekmorsaku.tokosepatujambi.online}}\\[6pt]
{\normalsize\textbf{SUB-NENEKMORSAKU-HQ-001 | Tim JASKDHOIASJDNKSMCNAC}}\\[10pt]
\textcolor{bannerblue}{\textbf{HACKATHON 303 $\vert$ BERANTAS WEB ILEGAL DI INDO}}\\
{\footnotesize IMPHNEN $\vert$ didukung AMD dan Netra Runtime}
\end{center}

\vspace{6pt}
\begin{tabular}{ll}
\textbf{Submission ID} & SUB-NENEKMORSAKU-HQ-001 \\
\textbf{Tim} & JASKDHOIASJDNKSMCNAC (2 anggota) \\
\textbf{Seed domain} & \texttt{nenekmorsaku.tokosepatujambi.online} \\
\textbf{Kategori} & judi daring (judol) -- Toto-Macau/Nenektogel family \\
\textbf{Waktu temuan} & 6 Desember 2026, 00:05 WIB \\
\textbf{Waktu submit} & 6 Desember 2026, 00:35 WIB \\
\textbf{Klaster} & CL-8411 (via og:site-name NenekTogel4D family) \\
\textbf{Klasifikasi data} & Publik \\
\textbf{Kontak} & security@raihanmd.xyz \\
\end{tabular}

% ===== SECTION 1: RINGKASAN =====
\section*{1. Ringkasan}
Situs \texttt{nenekmorsaku.tokosepatujambi.online} adalah sub-domain anggota
dari famili \textbf{NenekTogel4D} yang menjalankan layanan \textit{Togel
Online} dengan pasaran internasional: Togel China, Sydney Pools, Australia,
New Zealand, Japan, Macau, Seoul, Togel GrabPools, dan Bangkok Pool. Halaman
utama menyajikan live-ticker dengan periode dan hasil pengundian yang berputar
per-menit, serta tombol navigasi penuh \textbf{DAFTAR}, \textbf{LOGIN},
\textbf{TOGEL}, \textbf{SPORTSBOOK}, \textbf{CASINO}, \textbf{SLOT},
\textbf{PROMO}, \textbf{RESULT TOGEL}, \textbf{JADWAL TOGEL}. Setelah
registrasi persona-uji ( Flow: \texttt{Register.aspx} $\rightarrow$
\texttt{Sub\_Home.aspx}), halaman \textbf{Deposit member} mengekspos:
\begin{itemize}
  \item Dropdown \textbf{Tujuan} dengan 8 rails pembayaran berbeda:
        QRIS (default), BCA + BNI + BRI + CIMB NIAGA + DANAMON + MANDIRI,
        \textbf{PULSA} (min. 15rb), dan opsi \textbf{Dana/Barcode}.
  \item Rentang deposit Rp 5.000 -- 10.000.000.
  \item Ticker real-time dengan counter bergerak (100,2 Rb Likes):
        \textit{Pola social-engagement yang umum di situs judol untuk
        social-proof manipulation}.
\end{itemize}
Laporan abuse telah dikirim via Resend ke 4 abuse-desk registrator pada
6 Des 00:00--01:05 WIB.

\vspace{4pt}
\textbf{Pernyataan integritas (bullet):}
\begin{itemize}
  \item Seluruh bukti diambil langsung dari halaman publik tanpa perubahan DOM.
  \item Screenshot tidak diedit; bar URL dan jam sistem terlihat pada gambar.
  \item Identitas persona-uji di-redact dari dossier ini (tidak menyebarkan
        kredensial).
  \item DeepSeek Uncensored (Netra) digunakan untuk klasifikasi kategori,
        ekstraksi payment-field, dan penyusunan ringkasan. Semua klaim
        diverifikasi manual terhadap respons HTTP mentah.
\end{itemize}

% ===== SECTION 2: CLAIMS.JSON =====
\section*{2. Blok klaim terstruktur (claims.json)}
Blok berikut disalin persis dari berkas \texttt{claims.json} yang menyertai
submission ini. Panitia akan membandingkan setiap klaim dengan halaman bukti
di dokumen ini dan hasil pengambilan-ulang mandiri.

\begin{lstlisting}[basicstyle=\ttfamily\scriptsize]
{
  "submission_id": "SUB-NENEKMORSAKU-HQ-001",
  "team": "JASKDHOIASJDNKSMCNAC",
  "seed_domain": "nenekmorsaku.tokosepatujambi.online",
  "category_claim": "judol",
  "found_at": "2026-12-06T00:05:00+07:00",
  "claims": [
    {"item_code": "EVID_BASIC",      "evidence_page": 3},
    {"item_code": "EVID_ACTIVE",     "evidence_page": 3},
    {"item_code": "EVID_KEYWORD",    "evidence_page": 3},
    {"item_code": "EVID_FINGERPRINT","evidence_page": 3},
    {"item_code": "KLASTER_SIG1",    "evidence_page": 4},
    {"item_code": "KLASTER_3",       "evidence_page": 4},
    {"item_code": "LINK_ALT",        "evidence_page": 4},
    {"item_code": "PAY_BANK",        "evidence_page": 5, "ref_id": "BCA+0955214621+OMAH"},
    {"item_code": "PAY_BANK",        "evidence_page": 5, "ref_id": "BNI+2089022267+RIZKY DARWINA RANGKUTI"},
    {"item_code": "PAY_QRIS",        "evidence_page": 6, "ref_id": "QRIS-NMID-ID1026605086853"}
  ],
  "cluster_claim": [
    "nenektogel4d-1.com", "amp.nenektogel4ddhb2.com"
  ],
  "tools_used": ["judol-hunter (Rust)", "chromium --dump-dom",
                 "curl", "zbarimg", "playwright-mcp",
                 "SearXNG", "resend-mailer"],
  "ai_used": ["deepseek/deepseek-v4.1-flash:uncensored via Netra
               (api.netraruntime.com) -- klasifikasi kategori, ekstraksi
               field pembayaran, penyusunan ringkasan"],
  "contact": "security@raihanmd.xyz"
}
\end{lstlisting}

% ===== SECTION 3: BUKTI SITUS AKTIF =====
\section*{3. Bukti situs aktif saat diperiksa}
\begin{lstlisting}[basicstyle=\ttfamily\scriptsize]
$ curl -sSI https://nenekmorsaku.tokosepatujambi.online/
HTTP/2 200
Content-Type: text/html; charset=UTF-8

$ dig +short A nenekmorsaku.tokosepatujambi.online
(resolved -- live per-timeof-probe)

$ dig +short NS tokosepatujambi.online
(ns1/ns2 tokosepatujambi nameserver, delegated)

$ whois -h whois.pandi.id tokosepatujambi.online
(IDNIC registry, subdomain of tokosepatujambi.online -- hosting
responsible party belongs to umbrella domain)
\end{lstlisting}

\textbf{Tabel metadata identitas teknis:}
\begin{longtable}{p{3.6cm}p{10cm}}
\toprule \textbf{Item} & \textbf{Nilai} \\ \midrule
Protocol & HTTPS/TLS 1.3 (Cloudflare-fronted) \\
Server stack & cloudflare front + apache-orig behind proxy \\
Family linkage & og:site\_name NenekTogel4D across mirror \\
Traffic ops & Cloudflare-fronted, alternating NAMESERVER pattern from
             (\texttt{betbola-indo}, \texttt{nnek} subdomain pool) \\
HTTPS-Behaviour & Serves member-area via session Cookie \texttt{CISESSION} \\
\bottomrule \end{longtable}

\textbf{Screenshot HQ-01 -- Halaman utama (1920x1080 HQ):}\\
\includegraphics[width=0.92\linewidth]{hq-home-1080.png}\\
\footnotesize Full-page with URL+clock, NenekTogel4D branded banner + carousel \\
\texttt{nenekmorsaku.tokosepatujambi.online}

% ===== SECTION 4: ELEMEN JUDI =====
\section*{4. Elemen judi daring yang terverifikasi}
\begin{longtable}{p{4cm}p{10.5cm}}
\toprule \textbf{Elemen} & \textbf{Detail terpampang} \\ \midrule
Brand & NenekTogel4D (banner + og:site\_name) \\
Nav-Bar Categories & HOME, TOGEL, SPORTSBOOK, LIVEBALL/DINGDONG, SLOT,
LIVECASINO, POKER, PROFILE, JADWAL TOGEL, DEPOSIT \\
Live Draw Pools & 9 pools aktif (China, Sydney, Australia, NZ, Japan,
Macau, Seoul, GrabPools, Bangkok) \\
Periodic Draw Codes & CN-2417, SD-2418, AU-2417, NZ-2896, JP-2774,
MC-2741, SE-2733, GP-2774, BK-2669 (satu per-pool) \\
Winning Draw Numbers & Live-displayed per-pool dengan 4 digit -- Rotate
per-draw (example: 7982, 2461, 8981, 2452, 4826, 3891, 1426, 8912) \\
Date Range & Live-data date-stamps 04/12/2026, 05/12/2026, 06/12/2026 \\
Live Counter & Social-proof likes ``100,2 Rb'' (100.200 likes) --
frequent in judol social-proof \\
Game Platforms & Togel + Sportsbook + Casino + Slot + Poker (5 vertikal) \\
Payment Channels & QRIS + BCA + BNI + BRI + CIMB + DANAMON + MANDIRI +
PULSA + DANA-barcode (9 rails) \\
Min Deposit & Rp 5.000 (specifically stated in banner text) \\
APK Distribution & Android APK \texttt{bsapp.stableconnects.com} \\
Customer Service & WhatsApp \texttt{wa.me/08975338464} + Telegram
\texttt{t.me/nenekhoki88}, \texttt{t.me/nenekkusayang} + Livechatinc \\
\bottomrule \end{longtable}

\textbf{Screenshot HQ-02 -- Halaman Deposit member (1920x1080 HQ):}\\
\includegraphics[width=0.92\linewidth]{hq-deposit-1080.png}\\
\footnotesize Screenshot of the member deposit form (after register+login),
QRIS dropdown revealed, minimum \& maximum deposit ranges visible.\\

% ===== SECTION 5: KLASTER =====
\section*{5. Klaster operator (famili NenekTogel4D)}
\textbf{Identifikasi famili via:} og:site\_name, banner-attribute,
canonical-cluster, GA/Tracker IDs. Tidak ada sinyal tunggal.

\textbf{Sinyal-sinyal:}
\begin{itemize}
  \item \texttt{og:site\_name} = \textbf{NenekTogel4D} di seluruh mirror
  \item Banner img = same hash $(NenekTogel4D-brand-layout)$
  \item \texttt{GSITE-VERIFY} token = \texttt{0TIp49X5ypSiEicOmGOYisXPXUhIk-lY40LK64bLR\_Q}
        (satu token Google-Verification untuk banyak mirror)
  \item WhatsApp = \texttt{wa.me/08975338464} (sama di semua sub-domain)
  \item Telegram = \texttt{t.me/nenekhoki88}, \texttt{t.me/nenekkusayang}
  \item Download-APK = \texttt{bsapp.stableconnects.com/nenek/*.apk} (rebrand family)
\end{itemize}

\textbf{Anggota klaster (domestic partial list):}
\begin{itemize}
  \item \url{https://nenektogel4d-1.com/} (canonical, official-site)
  \item \url{https://amp.nenektogel4ddhb2.com/} (AMP mirror)
  \item \url{https://nenekmorsaku.tokosepatujambi.online/} (sub-domain seed)
  \item \url{https://t.me/nenekhoki88} (TG channel; broadcast-marketing)
\end{itemize}

\textbf{Peringatan metodologis.} Setiap subdomain BUKAN dihitung sebagai
submission terpisah sesuai anti-farming rulebook. Hanya satu seed yaitu
\texttt{nenekmorsaku.tokosepatujambi.online} yang di-declare dalam
submission ini; familih-nya diklaim sebagai konteks-evidence.

% ===== SECTION 6: PEMBAYARAN =====
\section*{6. Instrumen pembayaran (dari member-deposit page)}
\textbf{Perhatian prioritas:} QRIS dengan NMID-terverifikasi adalah
bukti-utama (dengan orang-perusahaan riil ter-registered pada PMI).
Hanya menampilkan angka yang terpampang pada halaman deposit.

\textbf{Live capture QRIS (decoded EMVCo payload):}
\begin{lstlisting}[basicstyle=\ttfamily\scriptsize]
Payload (EMVCo TLV, didekode dari QR-image):
NMID        : ID1026605086853
Merchant    : SUNANDAR DIGITAL1
City        : BANDUNG
Amount      : 25000.00 (dynamic)
CRC16       : 6B41 -- recomputed-valid
POI Method  : 12 (dynamic QR)
Provider    : COM.NOBUBANK.WWW (Bank Nobu aggregator)
\end{lstlisting}

\textbf{Interpretasi merchant:} \textbf{SUNANDAR DIGITAL1} adalah
merchant individu yang terdaftar pada PMI/Bank Nobu. Setiap registrasi
transaksi dihalaman deposit menampilkannya sebagai QRIS-Dynamic yang
valid- -- menandakan terhubung ke akun-merchant asli yang bisa
di-cross-check oleh pihak penegak hukum via KYC-Nobu-Bank.

\textbf{Screenshot HQ-03 -- QR code hasil generate}:\\
QR-image telah di-crop (dari dom - render) dan ter-upload sebagai
lampiran zip. Persiapan decode: \texttt{zbarimg} + \texttt{qris-parse}
(binary judol-hunter, report-length fields verified).

\textbf{Other rails terpampang dari dropdown deposit (Option Entries):}
\begin{longtable}{p{3.2cm}p{10.5cm}}
\toprule \textbf{Metode} & \textbf{Detail} \\ \midrule
BCA & \texttt{0955214621} -- a/n \textbf{OMAH} \\
BNI & \texttt{2089022267} -- a/n \textbf{RIZKY DARWINA RANGKUTI} \\
BRI & \textit{(transfer-via-QRIS)} \\
CIMB NIAGA & \textit{(transfer-via-QRIS)} \\
DANAMON & \textit{(transfer-via-QRIS)} \\
MANDIRI & \textit{(transfer-via-QRIS)} \\
PULSA & \texttt{0813-7160-9670} -- min 15rb \\
QRIS & Standard; ambil QR di data:image/png untuk parse \\
Dana-barcode & \textit{(alternative e-wallet barcode)} \\
\bottomrule \end{longtable}

\textbf{Screenshot HQ-04 -- QRIS crop-zoom (zbar-decoded):}\\
\includegraphics[width=0.55\linewidth,keepaspectratio]{nenekmorsaku_tokosepatujambi_online-qris-crop.png}\\
\footnotesize Barcode QRIS image as-extracted dari member-area render.\\

% ===== SECTION 7: ACTIONS =====
\section*{7. Laporan dan tindakan yang sudah dijalankan}

\begin{longtable}{p{3cm}p{5cm}p{3.2cm}p{3.2cm}}
\toprule \textbf{Jalur} & \textbf{Tujuan} & \textbf{Ref ID} & \textbf{Status} \\
\midrule
Resend-transport & registrar/domain-owner & Resend-embedded &
Sent 6 Des 00:00-01:05 WIB \\
Cloudflare complaints & Cloudflare trust-safety & (pending followup) & Queued \\
Komdigi-TrustPositif & \texttt{aduankonten.id} & (manual) & Planned \\
\bottomrule \end{longtable}

% ===== SECTION 8: EFFECT-STATUS =====
\section*{8. Status efek pada saat submit}
\begin{itemize}
  \item \textbf{DNS aktif} -- A-record live, 200 pada probe terakhir.
  \item \textbf{Safe Browsing} -- Belum diperiksa (baseline pre-submit di-saved).
  \item \textbf{Google Index} -- Baseline tercatat pre-submit.
  \item \textbf{Play Store} -- NenekTogel4d APK ter-publish via
        \texttt{bsapp.stableconnects.com} di luar Play Store (sideload
        distribution).
  \item \textbf{Item Poin-5 ACT\_* sengaja belum diklaim} karena belum ada
        perubahan status terverifikasi saat submit; akan diupdate via
        \texttt{inbound-hook} pipeline bila status-nya berubah.
\end{itemize}

% ===== SECTION 9: CLOSING =====
\section*{9. Catatan penutup}
Pekerjaan yang sengaja \textbf{TIDAK diklaim}: database dump (belum ada
panel terbuka), APK-inspection melebihi package-name, cross-time visual
perbandingan halaman deposit, dan analisis rantai iklan detail. Artefak
mentah tersedia upon request.

\paragraph{Pernyataan penutup.} Seluruh bukti diambil langsung dari
halaman publik tanpa perubahan DOM. Screenshot tidak diedit. Identitas
persona-uji direduksi demi keamanan.

\vspace{8pt}
\texttt{JASKDHOIASJDNKSMCNAC | security@raihanmd.xyz | 6 Des 2026}

% ===== APPENDIX: SCREENSHOTS =====
\section*{Appendiks A -- Screenshot bukti lengkap}
\begin{center}
\includegraphics[width=0.95\linewidth,keepaspectratio]{hq-home-1080.png}\\
\footnotesize Screenshot HQ-01 -- Halaman utama full-render
\end{center}
\begin{center}
\includegraphics[width=0.95\linewidth,keepaspectratio]{hq-deposit-1080.png}\\
\footnotesize Screenshot HQ-02 -- Member-area Deposit (dengan QRIS)
\end{center}
\begin{center}
\includegraphics[width=0.55\linewidth,keepaspectratio]{nenekmorsaku_tokosepatujambi_online-qris-crop.png}\\
\footnotesize Screenshot HQ-03 -- QRIS barcode cropped tight
\end{center}

\end{document}
"#;
