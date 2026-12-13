import { AppWindow, Disc, FileIcon, FileText, FileVideo, FileZip, Image, Magnet, Music, Pdf, type AppIcon } from "@/components/ui/icons";
import { cn } from "@/lib/utils";

type Kind = "archive" | "disc" | "video" | "audio" | "program" | "pdf" | "document" | "image" | "torrent" | "other";

const EXT: Record<string, Kind> = {};
const add = (kind: Kind, list: string) => list.split(" ").forEach((e) => (EXT[e] = kind));
add("archive", "zip rar 7z tar gz tgz bz2 xz zst lz cab arj");
add("disc", "iso img dmg vhd vhdx vmdk bin cue");
add("video", "mp4 mkv avi mov webm wmv flv m4v ts mpg mpeg");
add("audio", "mp3 flac wav ogg m4a aac opus wma");
add("program", "exe msi msix appx deb rpm appimage apk pkg sh bat");
add("pdf", "pdf");
add("document", "doc docx odt rtf txt md xls xlsx ods csv ppt pptx odp epub");
add("image", "jpg jpeg png gif webp svg bmp tif tiff heic avif");

const LOOK: Record<Kind, { Icon: AppIcon; tone: string }> = {
  archive: { Icon: FileZip, tone: "tile-amber" },
  disc: { Icon: Disc, tone: "tile-blue" },
  video: { Icon: FileVideo, tone: "tile-violet" },
  audio: { Icon: Music, tone: "tile-violet" },
  program: { Icon: AppWindow, tone: "tile-teal" },
  pdf: { Icon: Pdf, tone: "tile-red" },
  document: { Icon: FileText, tone: "tile-slate" },
  image: { Icon: Image, tone: "tile-blue" },
  torrent: { Icon: Magnet, tone: "tile-teal" },
  other: { Icon: FileIcon, tone: "tile-slate" },
};

export function fileKind(filename: string, isTorrent = false): Kind {
  if (isTorrent) return "torrent";
  const dot = filename.lastIndexOf(".");
  return (dot > 0 && EXT[filename.slice(dot + 1).toLowerCase()]) || "other";
}

/** A tinted square with an icon for the file's type (design: List and Detailed views). */
export function FileTypeTile({
  filename,
  isTorrent,
  size = "md",
  className,
}: {
  filename: string;
  isTorrent?: boolean;
  size?: "sm" | "md";
  className?: string;
}) {
  const { Icon, tone } = LOOK[fileKind(filename, isTorrent)];
  return (
    <span
      aria-hidden
      className={cn(
        "inline-flex shrink-0 items-center justify-center",
        size === "sm" ? "h-7 w-7 rounded-md" : "h-10 w-10 rounded-lg",
        tone,
        className
      )}
    >
      <Icon className={size === "sm" ? "h-4 w-4" : "h-[22px] w-[22px]"} />
    </span>
  );
}
