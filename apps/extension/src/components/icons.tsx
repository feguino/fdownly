/**
 * The extension's icon set: Hugeicons Stroke Rounded, the same set and names
 * as the desktop app (apps/desktop/src/components/ui/icons.tsx). Size icons
 * with Tailwind classes; colour follows `currentColor`.
 */
import { forwardRef } from 'react';
import { HugeiconsIcon, type HugeiconsProps, type IconSvgElement } from '@hugeicons/react';
import {
  Add01Icon,
  AlertCircleIcon,
  AppWindowIcon,
  Cancel01Icon,
  CdIcon,
  CheckmarkCircle02Icon,
  ClipboardIcon,
  Download04Icon,
  File02Icon,
  FileTextIcon,
  FileZipIcon,
  Globe02Icon,
  Image01Icon,
  Key01Icon,
  Link01Icon,
  LinkSquare02Icon,
  Loading03Icon,
  MusicNote01Icon,
  PauseIcon,
  Pdf02Icon,
  PlayIcon,
  Refresh01Icon,
  RotateLeft01Icon,
  Settings01Icon,
  Unlink01Icon,
  Video01Icon,
} from '@hugeicons/core-free-icons';

export type IconProps = Omit<HugeiconsProps, 'icon' | 'ref'>;
export type AppIcon = ReturnType<typeof make>;

function make(icon: IconSvgElement, name: string) {
  const C = forwardRef<SVGSVGElement, IconProps>(function Icon(
    { size = 24, strokeWidth = 1.8, ...rest },
    ref,
  ) {
    return (
      <HugeiconsIcon
        ref={ref}
        icon={icon}
        size={size}
        strokeWidth={strokeWidth}
        aria-hidden={rest['aria-label'] ? undefined : true}
        {...rest}
      />
    );
  });
  C.displayName = name;
  return C;
}

export const AlertCircle = make(AlertCircleIcon, 'AlertCircle');
export const AppWindow = make(AppWindowIcon, 'AppWindow');
export const CheckCircle = make(CheckmarkCircle02Icon, 'CheckCircle');
export const Clipboard = make(ClipboardIcon, 'Clipboard');
export const Disc = make(CdIcon, 'Disc');
export const Download = make(Download04Icon, 'Download');
export const ExternalLink = make(LinkSquare02Icon, 'ExternalLink');
export const FileIcon = make(File02Icon, 'FileIcon');
export const FileText = make(FileTextIcon, 'FileText');
export const FileVideo = make(Video01Icon, 'FileVideo');
export const FileZip = make(FileZipIcon, 'FileZip');
export const Globe = make(Globe02Icon, 'Globe');
export const Image = make(Image01Icon, 'Image');
export const Key = make(Key01Icon, 'Key');
export const Link = make(Link01Icon, 'Link');
export const Loader = make(Loading03Icon, 'Loader');
export const Music = make(MusicNote01Icon, 'Music');
export const Pause = make(PauseIcon, 'Pause');
export const Pdf = make(Pdf02Icon, 'Pdf');
export const Play = make(PlayIcon, 'Play');
export const Plus = make(Add01Icon, 'Plus');
export const Refresh = make(Refresh01Icon, 'Refresh');
export const RotateCcw = make(RotateLeft01Icon, 'RotateCcw');
export const Settings = make(Settings01Icon, 'Settings');
export const Unlink = make(Unlink01Icon, 'Unlink');
export const X = make(Cancel01Icon, 'X');
