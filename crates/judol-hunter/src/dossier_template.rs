// LaTeX TEMPLATE — split into named sections so sub-agents can populate
// individual segments. Compiled via pdflatex/xelatex 2-pass.
// Style mirrors docs/template_reference.pdf (contoh-submission.pdf panitia).

pub const PREAMBLE_TEX: &str = r#"\documentclass[11pt,a4paper]{article}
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
\definecolor{bannerblue}{RGB}{0,90,180}
\pagestyle{fancy}
\fancyhf{}
\fancyhead[L]{\scriptsize\textbf{HACKATHON 303 $\vert$ BERANTAS WEB ILEGAL DI INDO}}
\fancyhead[R]{\scriptsize IMPHNEN $\vert$ didukung AMD dan Netra Runtime}
\fancyfoot[C]{\scriptsize Hackathon 303 $\vert$ IMPHNEN 2026}
\hypersetup{colorlinks=true,linkcolor=blue,urlcolor=blue}
\lstset{basicstyle=\ttfamily\scriptsize,breaklines=true,frame=single}
\newcommand{\claimtbl}[1]{\begin{longtable}{p{3.2cm}p{8cm}cc}
\toprule \textbf{item\_code} & \textbf{Dasar klaim} & \textbf{Poin} & \textbf{Bukti} \\ \midrule #1 \bottomrule \end{longtable}}
\begin{document}"#;

pub const COVER_SUBTITLE_FMT: &str = r#"\begin{center}
{\Large\textbf{Dossier Temuan}}\\[3pt]
{\large\texttt{%SEED%}}\\[2pt]
{\normalsize\textbf{%SUB-ID% | Tim %TEAM%}}\\[10pt]
\textcolor{bannerblue}{\textbf{HACKATHON 303 $\vert$ BERANTAS WEB ILEGAL DI INDO}}\\
{\footnotesize IMPHNEN $\vert$ didukung AMD dan Netra Runtime}
\end{center}"#;

/// Frame that each sub-agent emits for its assigned section. Placeholders:
///   %%SECTION_TITLE%%    e.g. "Klaster operator"
///   %%CONTENT%%          raw LaTeX content of the section body
///   %%PAGE_ANCHOR%%      optional \label for cross-ref
pub const SECTION_FRAME: &str = r#"\section*{%%SECTION_TITLE%%}%%PAGE_ANCHOR%%
%%CONTENT%%
"#;

pub const FOOTER: &str = r#"\end{document}"#;
