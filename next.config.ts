import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  /* Vercel usa su propio sistema de build — no necesitamos standalone */
  typescript: {
    ignoreBuildErrors: true,
  },
  reactStrictMode: false,
};

export default nextConfig;
