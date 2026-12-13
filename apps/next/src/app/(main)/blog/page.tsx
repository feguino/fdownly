import { BlogIndexPage, blogMetadata } from "@/components/pages/blog";

export const metadata = blogMetadata("en");

export default function Page() {
  return <BlogIndexPage locale="en" />;
}
