/**
 * The app's icon set: Hugeicons Stroke Rounded (free set, MIT licence, see
 * THIRD_PARTY_NOTICES). Every icon is exported under one stable name, so the
 * rest of the app never imports an icon library directly and the set can be
 * changed here alone.
 *
 * Icons take the usual SVG props plus `size` and `strokeWidth`. Size them with
 * Tailwind classes (`h-4 w-4`) like any other element; colour follows
 * `currentColor`.
 */
import { forwardRef } from "react";
import { HugeiconsIcon, type HugeiconsProps, type IconSvgElement } from "@hugeicons/react";
import {
  PinIcon,
  LiveStreaming01Icon,
  Activity01Icon,
  Add01Icon,
  AddSquareIcon,
  Alert02Icon,
  AlertCircleIcon,
  AppWindowIcon,
  Archive02Icon,
  ArrowDown01Icon,
  ArrowDown02Icon,
  ArrowDownDoubleIcon,
  ArrowLeft01Icon,
  ArrowRight01Icon,
  ArrowUp01Icon,
  ArrowUp02Icon,
  ArrowUpDoubleIcon,
  ArrowUpDownIcon,
  Bug01Icon,
  Calendar03Icon,
  Cancel01Icon,
  CancelCircleIcon,
  CdIcon,
  CheckmarkCircle02Icon,
  CheckmarkSquare02Icon,
  ChromeIcon,
  CircleIcon,
  ClipboardCopyIcon,
  ClipboardIcon,
  ClipboardPasteIcon,
  Clock01Icon,
  Coffee01Icon,
  ComputerIcon,
  ComputerTerminal01Icon,
  Copy01Icon,
  CopyCheckIcon,
  DashboardSpeed02Icon,
  DashedLineCircleIcon,
  DatabaseIcon,
  Delete02Icon,
  Download04Icon,
  Edit02Icon,
  EraserIcon,
  FilterRemoveIcon,
  Book02Icon,
  Briefcase01Icon,
  Camera01Icon,
  HeadphonesIcon,
  SmartPhone01Icon,
  Tv01Icon,
  File01Icon,
  File02Icon,
  FileDownloadIcon,
  FileImportIcon,
  FileTextIcon,
  FileUploadIcon,
  FileZipIcon,
  FlashIcon,
  FloppyDiskIcon,
  Folder01Icon,
  FolderAddIcon,
  FolderDownloadIcon,
  FolderImportIcon,
  FolderOpenIcon,
  FolderRemoveIcon,
  FolderSearchIcon,
  GameController01Icon,
  GithubIcon,
  Globe02Icon,
  ChartColumnIcon,
  HardDriveIcon,
  HeartHandshakeIcon,
  HeartIcon,
  HeartPulseIcon,
  HistoryIcon,
  HourglassIcon,
  Image01Icon,
  InboxIcon,
  InformationCircleIcon,
  Key01Icon,
  Layers01Icon,
  LayoutBottomIcon,
  LayoutThreeColumnIcon,
  LeftToRightListBulletIcon,
  Link01Icon,
  Link02Icon,
  LinkSquare02Icon,
  ListViewIcon,
  Loading03Icon,
  LockIcon,
  MagnetIcon,
  MehIcon,
  Message01Icon,
  MinusSignIcon,
  Moon02Icon,
  MoreHorizontalIcon,
  MoreVerticalIcon,
  MusicNote01Icon,
  NetworkIcon,
  Notification01Icon,
  PackageIcon,
  PackageOpenIcon,
  PaintBoardIcon,
  PauseIcon,
  Pdf02Icon,
  PencilEdit02Icon,
  PlayIcon,
  Plug01Icon,
  PlugSocketIcon,
  PowerServiceIcon,
  Queue02Icon,
  Refresh01Icon,
  RotateLeft01Icon,
  RouterIcon,
  Sad01Icon,
  Search01Icon,
  SecurityCheckIcon,
  Settings01Icon,
  Settings02Icon,
  Share08Icon,
  Shield01Icon,
  SidebarLeft01Icon,
  SidebarLeftIcon,
  SidebarRightIcon,
  SlidersHorizontalIcon,
  SmileIcon,
  SortByDown01Icon,
  SortByUp01Icon,
  SourceCodeIcon,
  SparklesIcon,
  SquareIcon,
  StarIcon,
  StopIcon,
  Sun03Icon,
  TableIcon,
  Tag01Icon,
  Task01Icon,
  TaskAdd01Icon,
  TextFontIcon,
  Tick02Icon,
  Timer01Icon,
  TranslateIcon,
  UnavailableIcon,
  Unlink01Icon,
  Upload04Icon,
  Video01Icon,
  ViewIcon,
  ViewOffIcon,
  Wrench01Icon,
} from "@hugeicons/core-free-icons";

export type IconProps = Omit<HugeiconsProps, "icon" | "altIcon" | "showAlt">;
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
        aria-hidden={rest["aria-label"] ? undefined : true}
        {...rest}
      />
    );
  });
  C.displayName = name;
  return C;
}

export const Activity = make(Activity01Icon, "Activity");
export const AlertCircle = make(AlertCircleIcon, "AlertCircle");
export const AlertTriangle = make(Alert02Icon, "AlertTriangle");
export const Archive = make(Archive02Icon, "Archive");
export const ArrowDown = make(ArrowDown02Icon, "ArrowDown");
export const ArrowDownToLine = make(ArrowDownDoubleIcon, "ArrowDownToLine");
export const ArrowUp = make(ArrowUp02Icon, "ArrowUp");
export const ArrowUpDown = make(ArrowUpDownIcon, "ArrowUpDown");
export const ArrowUpToLine = make(ArrowUpDoubleIcon, "ArrowUpToLine");
export const Ban = make(UnavailableIcon, "Ban");
export const Bug = make(Bug01Icon, "Bug");
export const Check = make(Tick02Icon, "Check");
export const CheckCircle2 = make(CheckmarkCircle02Icon, "CheckCircle2");
export const CheckSquare = make(CheckmarkSquare02Icon, "CheckSquare");
export const ChevronDown = make(ArrowDown01Icon, "ChevronDown");
export const ChevronRight = make(ArrowRight01Icon, "ChevronRight");
export const ChevronUp = make(ArrowUp01Icon, "ChevronUp");
export const ChevronsDown = make(ArrowDownDoubleIcon, "ChevronsDown");
export const ChevronsUp = make(ArrowUpDoubleIcon, "ChevronsUp");
export const Chrome = make(ChromeIcon, "Chrome");
export const Circle = make(CircleIcon, "Circle");
export const CircleDashed = make(DashedLineCircleIcon, "CircleDashed");
export const CircleSlash = make(UnavailableIcon, "CircleSlash");
export const ClipboardCopy = make(ClipboardCopyIcon, "ClipboardCopy");
export const Pin = make(PinIcon, "Pin");
export const Clock = make(Clock01Icon, "Clock");
export const Coffee = make(Coffee01Icon, "Coffee");
export const Columns3 = make(LayoutThreeColumnIcon, "Columns3");
export const Copy = make(Copy01Icon, "Copy");
export const Download = make(Download04Icon, "Download");
export const DownloadIcon = Download;
export const ExternalLink = make(LinkSquare02Icon, "ExternalLink");
export const Eye = make(ViewIcon, "Eye");
export const EyeOff = make(ViewOffIcon, "EyeOff");
export const FileIcon = make(File02Icon, "FileIcon");
export const Folder = make(Folder01Icon, "Folder");
export const FolderDown = make(FolderDownloadIcon, "FolderDown");
export const FolderInput = make(FolderImportIcon, "FolderInput");
export const FolderOpen = make(FolderOpenIcon, "FolderOpen");
export const FolderPlus = make(FolderAddIcon, "FolderPlus");
export const Frown = make(Sad01Icon, "Frown");
export const Gauge = make(DashboardSpeed02Icon, "Gauge");
export const Github = make(GithubIcon, "Github");
export const Globe = make(Globe02Icon, "Globe");
export const ChartColumn = make(ChartColumnIcon, "ChartColumn");
export const HardDrive = make(HardDriveIcon, "HardDrive");
export const Heart = make(HeartIcon, "Heart");
export const HeartHandshake = make(HeartHandshakeIcon, "HeartHandshake");
export const HeartPulse = make(HeartPulseIcon, "HeartPulse");
export const History = make(HistoryIcon, "History");
export const Hourglass = make(HourglassIcon, "Hourglass");
export const Inbox = make(InboxIcon, "Inbox");
export const Info = make(InformationCircleIcon, "Info");
export const KeyRound = make(Key01Icon, "KeyRound");
export const Layers = make(Layers01Icon, "Layers");
export const LayoutList = make(ListViewIcon, "LayoutList");
export const Link = make(Link01Icon, "Link");
export const Link2 = make(Link02Icon, "Link2");
export const Link2Off = make(Unlink01Icon, "Link2Off");
export const ListTodo = make(Task01Icon, "ListTodo");
export const Loader2 = make(Loading03Icon, "Loader2");
export const Lock = make(LockIcon, "Lock");
export const Magnet = make(MagnetIcon, "Magnet");
export const Meh = make(MehIcon, "Meh");
export const MessageSquare = make(Message01Icon, "MessageSquare");
export const Minus = make(MinusSignIcon, "Minus");
export const Network = make(NetworkIcon, "Network");
export const PackageOpen = make(PackageOpenIcon, "PackageOpen");
export const PanelBottomOpen = make(LayoutBottomIcon, "PanelBottomOpen");
export const PanelLeftClose = make(SidebarLeft01Icon, "PanelLeftClose");
export const PanelLeftOpen = make(SidebarLeftIcon, "PanelLeftOpen");
export const PanelRight = make(SidebarRightIcon, "PanelRight");
export const Pause = make(PauseIcon, "Pause");
export const Pencil = make(PencilEdit02Icon, "Pencil");
export const Play = make(PlayIcon, "Play");
export const Plus = make(Add01Icon, "Plus");
export const Power = make(PowerServiceIcon, "Power");
export const RefreshCw = make(Refresh01Icon, "RefreshCw");
export const Search = make(Search01Icon, "Search");
export const Settings2 = make(Settings02Icon, "Settings2");
export const Share2 = make(Share08Icon, "Share2");
export const ShieldAlert = make(Shield01Icon, "ShieldAlert");
export const ShieldCheck = make(SecurityCheckIcon, "ShieldCheck");
export const SortAsc = make(SortByUp01Icon, "SortAsc");
export const SortDesc = make(SortByDown01Icon, "SortDesc");
export const Sparkles = make(SparklesIcon, "Sparkles");
export const Square = make(SquareIcon, "Square");
export const Star = make(StarIcon, "Star");
export const Stop = make(StopIcon, "Stop");
export const Table2 = make(TableIcon, "Table2");
export const Terminal = make(ComputerTerminal01Icon, "Terminal");
export const Trash2 = make(Delete02Icon, "Trash2");
export const Unplug = make(PlugSocketIcon, "Unplug");
export const X = make(Cancel01Icon, "X");
export const XCircle = make(CancelCircleIcon, "XCircle");
export const Zap = make(FlashIcon, "Zap");
export const AddSquare = make(AddSquareIcon, "AddSquare");
export const AppWindow = make(AppWindowIcon, "AppWindow");
export const ArrowLeft = make(ArrowLeft01Icon, "ArrowLeft");
export const Bell = make(Notification01Icon, "Bell");
export const Box = make(PackageIcon, "Box");
export const Cable = make(Plug01Icon, "Cable");
export const Calendar = make(Calendar03Icon, "Calendar");
export const CheckCircle = make(CheckmarkCircle02Icon, "CheckCircle");
export const Clipboard = make(ClipboardIcon, "Clipboard");
export const ClipboardPaste = make(ClipboardPasteIcon, "ClipboardPaste");
export const Code = make(SourceCodeIcon, "Code");
export const CopyCheck = make(CopyCheckIcon, "CopyCheck");
export const Database = make(DatabaseIcon, "Database");
export const Disc = make(CdIcon, "Disc");
export const Edit = make(Edit02Icon, "Edit");
export const Eraser = make(EraserIcon, "Eraser");
export const FilterRemove = make(FilterRemoveIcon, "FilterRemove");
export const Book = make(Book02Icon, "Book");
export const Briefcase = make(Briefcase01Icon, "Briefcase");
export const Camera = make(Camera01Icon, "Camera");
export const Headphones = make(HeadphonesIcon, "Headphones");
export const Smartphone = make(SmartPhone01Icon, "Smartphone");
export const Tv = make(Tv01Icon, "Tv");
export const FileDown = make(FileDownloadIcon, "FileDown");
export const FileText = make(FileTextIcon, "FileText");
export const FileType = make(File01Icon, "FileType");
export const FileUp = make(FileUploadIcon, "FileUp");
export const FileVideo = make(Video01Icon, "FileVideo");
export const FileZip = make(FileZipIcon, "FileZip");
export const Radio = make(LiveStreaming01Icon, "Radio");
export const Film = make(Video01Icon, "Film");
export const FolderMinus = make(FolderRemoveIcon, "FolderMinus");
export const FolderSearch = make(FolderSearchIcon, "FolderSearch");
export const Gamepad2 = make(GameController01Icon, "Gamepad2");
export const Image = make(Image01Icon, "Image");
export const Import = make(FileImportIcon, "Import");
export const Languages = make(TranslateIcon, "Languages");
export const LinkIcon = make(Link01Icon, "LinkIcon");
export const ListPlus = make(TaskAdd01Icon, "ListPlus");
export const Monitor = make(ComputerIcon, "Monitor");
export const Moon = make(Moon02Icon, "Moon");
export const MoreHorizontal = make(MoreHorizontalIcon, "MoreHorizontal");
export const MoreVertical = make(MoreVerticalIcon, "MoreVertical");
export const Music = make(MusicNote01Icon, "Music");
export const Package = make(PackageIcon, "Package");
export const Palette = make(PaintBoardIcon, "Palette");
export const Pdf = make(Pdf02Icon, "Pdf");
export const Queue = make(Queue02Icon, "Queue");
export const QueueList = make(LeftToRightListBulletIcon, "QueueList");
export const RotateCcw = make(RotateLeft01Icon, "RotateCcw");
export const Router = make(RouterIcon, "Router");
export const Save = make(FloppyDiskIcon, "Save");
export const Settings = make(Settings01Icon, "Settings");
export const SlidersHorizontal = make(SlidersHorizontalIcon, "SlidersHorizontal");
export const Smile = make(SmileIcon, "Smile");
export const Sun = make(Sun03Icon, "Sun");
export const Tag = make(Tag01Icon, "Tag");
export const Timer = make(Timer01Icon, "Timer");
export const Type = make(TextFontIcon, "Type");
export const Upload = make(Upload04Icon, "Upload");
export const Wrench = make(Wrench01Icon, "Wrench");
