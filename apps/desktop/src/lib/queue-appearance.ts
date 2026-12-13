/** Queue icons. A queue stores an icon id. Colours are in app-colors. */
import {
  Book, Briefcase, Camera, Clock, Download, FileText, Film, Folder, FolderOpen, Gamepad2, Headphones,
  Image, Lock, Monitor, Moon, Music, Package, Palette, Pencil, Queue, Smartphone, Star, Tv, Wrench,
  type AppIcon,
} from "@/components/ui/icons";

export const DEFAULT_QUEUE_ICON = "queue";

/** Icons a queue can use. `emoji` is what older versions stored for it. */
export const QUEUE_ICONS: { id: string; icon: AppIcon; emoji?: string }[] = [
  { id: DEFAULT_QUEUE_ICON, icon: Queue },
  { id: "download", icon: Download },
  { id: "folder", icon: Folder, emoji: "📁" },
  { id: "folder-open", icon: FolderOpen, emoji: "📂" },
  { id: "package", icon: Package, emoji: "📦" },
  { id: "music", icon: Music, emoji: "🎵" },
  { id: "film", icon: Film, emoji: "🎬" },
  { id: "book", icon: Book, emoji: "📚" },
  { id: "image", icon: Image, emoji: "🖼️" },
  { id: "document", icon: FileText, emoji: "📄" },
  { id: "work", icon: Briefcase, emoji: "💼" },
  { id: "game", icon: Gamepad2, emoji: "🎮" },
  { id: "phone", icon: Smartphone, emoji: "📱" },
  { id: "computer", icon: Monitor, emoji: "💻" },
  { id: "tools", icon: Wrench, emoji: "🔧" },
  { id: "notes", icon: Pencil, emoji: "📝" },
  { id: "art", icon: Palette, emoji: "🎨" },
  { id: "camera", icon: Camera, emoji: "📷" },
  { id: "headphones", icon: Headphones, emoji: "🎧" },
  { id: "tv", icon: Tv, emoji: "📺" },
  { id: "lock", icon: Lock, emoji: "🔒" },
  { id: "star", icon: Star, emoji: "⭐" },
  { id: "clock", icon: Clock },
  { id: "moon", icon: Moon },
];

/** The icon id for a stored value: an id, an emoji from before, or nothing. */
export function queueIconId(stored: string | null | undefined): string {
  return QUEUE_ICONS.find((o) => o.id === stored || (!!stored && o.emoji === stored))?.id ?? DEFAULT_QUEUE_ICON;
}
