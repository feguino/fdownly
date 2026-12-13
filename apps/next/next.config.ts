import type { NextConfig } from "next";

// The site is built as plain static files in `out/`, which any static host
// (GitHub Pages, Cloudflare Pages) or a local file server can serve.
const nextConfig: NextConfig = {
	output: "export",
	// Each page becomes `page/index.html`, which static hosts serve without rewrites.
	trailingSlash: true,
	// Image optimization needs a server; serve the images as they are.
	images: { unoptimized: true },
};

export default nextConfig;
