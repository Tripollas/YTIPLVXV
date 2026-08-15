import type { Metadata } from "next";
import { Geist, Geist_Mono } from "next/font/google";
import "./globals.css";
import { Toaster } from "@/components/ui/toaster";

const geistSans = Geist({
  variable: "--font-geist-sans",
  subsets: ["latin"],
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "Foco ENB",
  description: "Tu colegio, tu voz, sin hate. Comparte logros, eventos y cosas positivas.",
  keywords: ["Foco ENB", "colegio", "comunidad", "estudiantes", "positivo"],
  authors: [{ name: "Foco ENB" }],
  openGraph: {
    title: "Foco ENB",
    description: "Tu colegio, tu voz, sin hate. Comparte logros, eventos y cosas positivas.",
    siteName: "Foco ENB",
    type: "website",
  },
  twitter: {
    card: "summary_large_image",
    title: "Foco ENB",
    description: "Tu colegio, tu voz, sin hate.",
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="es" suppressHydrationWarning>
      <head>
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link rel="preconnect" href="https://fonts.gstatic.com" crossOrigin="" />
        <link
          href="https://fonts.googleapis.com/css2?family=Space+Grotesk:wght@500;700&family=Inter:wght@400;600;800&display=swap"
          rel="stylesheet"
        />
      </head>
      <body
        className={`${geistSans.variable} ${geistMono.variable} antialiased bg-background text-foreground`}
      >
        {children}
        <Toaster />
        {/* Cloudflare Turnstile script — solo se carga si está configurado */}
        {process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && (
          <script
            async
            defer
            src="https://challenges.cloudflare.com/turnstile/v0/api.js"
          />
        )}
      </body>
    </html>
  );
}
