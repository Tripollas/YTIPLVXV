import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  typescript: {
    ignoreBuildErrors: true,
  },
  reactStrictMode: false,

  // Headers de seguridad globales
  async headers() {
    return [
      {
        source: "/(.*)",
        headers: [
          // HSTS: forzar HTTPS por 2 años (incluyendo subdominios)
          { key: "Strict-Transport-Security", value: "max-age=63072000; includeSubDomains; preload" },
          // Prevenir MIME sniffing
          { key: "X-Content-Type-Options", value: "nosniff" },
          // Prevenir clickjacking
          { key: "X-Frame-Options", value: "DENY" },
          // Referrer policy: solo enviar origin a terceros
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
          // Permissions policy: denegar cámaras, micrófonos, etc.
          { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=(), interest-cohort=()" },
          // Content Security Policy
          {
            key: "Content-Security-Policy",
            value: [
              "default-src 'self'",
              "script-src 'self' 'unsafe-inline' 'unsafe-eval' https://fonts.googleapis.com https://challenges.cloudflare.com https://ingesteer.services-prod.nsvcs.net",
              "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
              "font-src 'self' https://fonts.gstatic.com data:",
              "img-src 'self' data: https:",
              "connect-src 'self' https://challenges.cloudflare.com https://ingesteer.services-prod.nsvcs.net https://api.groq.com",
              "frame-ancestors 'none'",
              "form-action 'self'",
              "base-uri 'self'",
              "object-src 'none'",
              "frame-src https://challenges.cloudflare.com",
            ].join("; "),
          },
          // X-XSS-Protection (legacy pero buena práctica)
          { key: "X-XSS-Protection", value: "1; mode=block" },
        ],
      },
    ];
  },
};

export default nextConfig;
