import { AppWindow, Disc, FileIcon, FileText, FileVideo, FileZip, Image, Magnet, Music, Pdf, type AppIcon } from './icons';
import { cn } from '@/lib/utils';

/** A tinted square with an icon for the file's type, as in the app's download list. */

type Kind = 'archive' | 'disc' | 'video' | 'audio' | 'program' | 'pdf' | 'document' | 'image' | 'torrent' | 'other';

const EXT: Record<string, Kind> = {};
const add = (kind: Kind, list: string) => list.split(' ').forEach((e) => (EXT[e] = kind));
add('archive', 'zip rar 7z tar gz tgz bz2 xz zst lz cab arj');
add('disc', 'iso img dmg vhd vhdx vmdk bin cue');
add('video', 'mp4 mkv avi mov webm wmv flv m4v ts mpg mpeg');
add('audio', 'mp3 flac wav ogg m4a aac opus wma');
add('program', 'exe msi msix appx deb rpm appimage apk pkg sh bat');
add('pdf', 'pdf');
add('document', 'doc docx odt rtf txt md xls xlsx ods csv ppt pptx odp epub');
add('image', 'jpg jpeg png gif webp svg bmp tif tiff heic avif');

const LOOK: Record<Kind, { Icon: AppIcon; tone: string }> = {
  archive: { Icon: FileZip, tone: 'tile-amber' },
  disc: { Icon: Disc, tone: 'tile-blue' },
  video: { Icon: FileVideo, tone: 'tile-violet' },
  audio: { Icon: Music, tone: 'tile-violet' },
  program: { Icon: AppWindow, tone: 'tile-teal' },
  pdf: { Icon: Pdf, tone: 'tile-red' },
  document: { Icon: FileText, tone: 'tile-slate' },
  image: { Icon: Image, tone: 'tile-blue' },
  torrent: { Icon: Magnet, tone: 'tile-teal' },
  other: { Icon: FileIcon, tone: 'tile-slate' },
};

function fileKind(filename: string, isTorrent?: boolean): Kind {
  if (isTorrent) return 'torrent';
  const dot = filename.lastIndexOf('.');
  return (dot > 0 && EXT[filename.slice(dot + 1).toLowerCase()]) || 'other';
}

export function FileTypeTile({ filename, isTorrent }: { filename: string; isTorrent?: boolean }) {
  const { Icon, tone } = LOOK[fileKind(filename, isTorrent)];
  return (
    <span
      aria-hidden
      className={cn('inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-lg', tone)}
    >
      <Icon className="h-[22px] w-[22px]" />
    </span>
  );
}
