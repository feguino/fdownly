/**
 * The website's icon set, the same as the desktop app's: Hugeicons Stroke
 * Rounded (free set, MIT licence), drawn at the app's 1.8 stroke width.
 *
 * Every icon is exported here under one stable name, so pages never import an
 * icon library directly. Size icons with Tailwind classes (`h-4 w-4`); the
 * colour follows `currentColor`.
 *
 * The free Hugeicons set has no Firefox, Edge, Linux or Rust logos, so those
 * four brand marks come from Tabler.
 */
import { forwardRef, type SVGProps } from "react";
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react";
import {
  Activity01Icon,
  Alert02Icon,
  AlertDiamondIcon,
  AppleIcon,
  ArrowDown01Icon,
  ArrowLeft02Icon,
  ArrowRight01Icon,
  ArrowRight02Icon,
  ArrowUp01Icon,
  BalanceScaleIcon,
  Book02Icon,
  BrowserIcon,
  Bug01Icon,
  Calendar03Icon,
  Cancel01Icon,
  CheckmarkCircle02Icon,
  ChromeIcon,
  Clock01Icon,
  Coffee02Icon,
  ComputerIcon,
  ComputerTerminal01Icon,
  CookieIcon,
  Copy01Icon,
  Cursor01Icon,
  DashboardSpeed02Icon,
  Database01Icon,
  Download04Icon,
  FavouriteIcon,
  FileCodeIcon,
  FlashIcon,
  Folder02Icon,
  GitBranchIcon,
  GitForkIcon,
  GitPullRequestIcon,
  GithubIcon,
  Globe02Icon,
  Idea01Icon,
  InformationCircleIcon,
  LicenseIcon,
  LinkSquare02Icon,
  Loading03Icon,
  LockKeyIcon,
  Menu01Icon,
  Menu02Icon,
  Moon02Icon,
  MoreHorizontalIcon,
  PaintBoardIcon,
  PauseIcon,
  PlayIcon,
  Plug01Icon,
  PuzzleIcon,
  ReactIcon,
  RefreshIcon,
  Search01Icon,
  Settings02Icon,
  Share08Icon,
  Shield01Icon,
  SourceCodeIcon,
  StarIcon,
  Sun03Icon,
  Tick02Icon,
  UnfoldMoreIcon,
  WindowsNewIcon,
} from "@hugeicons/core-free-icons";

export {
  IconBrandEdge,
  IconBrandFirefox,
  IconBrandRust,
  IconBrandUbuntu as IconBrandLinux,
} from "@tabler/icons-react";

export type IconProps = Omit<SVGProps<SVGSVGElement>, "ref"> & {
  size?: number | string;
  strokeWidth?: number;
};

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

export const IconActivityHeartbeat = make(Activity01Icon, "IconActivityHeartbeat");
export const IconAlertOctagon = make(AlertDiamondIcon, "IconAlertOctagon");
export const IconAlertTriangle = make(Alert02Icon, "IconAlertTriangle");
export const IconArrowLeft = make(ArrowLeft02Icon, "IconArrowLeft");
export const IconArrowRight = make(ArrowRight02Icon, "IconArrowRight");
export const IconArrowsSplit = make(GitForkIcon, "IconArrowsSplit");
export const IconBolt = make(FlashIcon, "IconBolt");
export const IconBook = make(Book02Icon, "IconBook");
export const IconBrandApple = make(AppleIcon, "IconBrandApple");
export const IconBrandChrome = make(ChromeIcon, "IconBrandChrome");
export const IconBrandGithub = make(GithubIcon, "IconBrandGithub");
export const IconBrandReact = make(ReactIcon, "IconBrandReact");
export const IconBrandWindows = make(WindowsNewIcon, "IconBrandWindows");
export const IconBrowser = make(BrowserIcon, "IconBrowser");
export const IconBug = make(Bug01Icon, "IconBug");
export const IconBulb = make(Idea01Icon, "IconBulb");
export const IconCalendarEvent = make(Calendar03Icon, "IconCalendarEvent");
export const IconCheck = make(Tick02Icon, "IconCheck");
export const IconChevronDown = make(ArrowDown01Icon, "IconChevronDown");
export const IconChevronRight = make(ArrowRight01Icon, "IconChevronRight");
export const IconChevronUp = make(ArrowUp01Icon, "IconChevronUp");
export const IconCircleCheck = make(CheckmarkCircle02Icon, "IconCircleCheck");
export const IconClock = make(Clock01Icon, "IconClock");
export const IconCode = make(SourceCodeIcon, "IconCode");
export const IconCoffee = make(Coffee02Icon, "IconCoffee");
export const IconCookie = make(CookieIcon, "IconCookie");
export const IconCopy = make(Copy01Icon, "IconCopy");
export const IconDatabase = make(Database01Icon, "IconDatabase");
export const IconDeviceDesktop = make(ComputerIcon, "IconDeviceDesktop");
export const IconDots = make(MoreHorizontalIcon, "IconDots");
export const IconDownload = make(Download04Icon, "IconDownload");
export const IconExternalLink = make(LinkSquare02Icon, "IconExternalLink");
export const IconFileCode = make(FileCodeIcon, "IconFileCode");
export const IconFolders = make(Folder02Icon, "IconFolders");
export const IconGauge = make(DashboardSpeed02Icon, "IconGauge");
export const IconGitBranch = make(GitBranchIcon, "IconGitBranch");
export const IconGitPullRequest = make(GitPullRequestIcon, "IconGitPullRequest");
export const IconHandClick = make(Cursor01Icon, "IconHandClick");
export const IconHeart = make(FavouriteIcon, "IconHeart");
export const IconInfoCircle = make(InformationCircleIcon, "IconInfoCircle");
export const IconLicense = make(LicenseIcon, "IconLicense");
export const IconList = make(Menu01Icon, "IconList");
export const IconLoader = make(Loading03Icon, "IconLoader");
export const IconLock = make(LockKeyIcon, "IconLock");
export const IconMenu2 = make(Menu02Icon, "IconMenu2");
export const IconMoon = make(Moon02Icon, "IconMoon");
export const IconPalette = make(PaintBoardIcon, "IconPalette");
export const IconPlayerPause = make(PauseIcon, "IconPlayerPause");
export const IconPlayerPlay = make(PlayIcon, "IconPlayerPlay");
export const IconPlugConnected = make(Plug01Icon, "IconPlugConnected");
export const IconPuzzle = make(PuzzleIcon, "IconPuzzle");
export const IconRefresh = make(RefreshIcon, "IconRefresh");
export const IconScale = make(BalanceScaleIcon, "IconScale");
export const IconSearch = make(Search01Icon, "IconSearch");
export const IconSelector = make(UnfoldMoreIcon, "IconSelector");
export const IconSettings = make(Settings02Icon, "IconSettings");
export const IconShare = make(Share08Icon, "IconShare");
export const IconShieldCheck = make(Shield01Icon, "IconShieldCheck");
export const IconStar = make(StarIcon, "IconStar");
export const IconSun = make(Sun03Icon, "IconSun");
export const IconTerminal2 = make(ComputerTerminal01Icon, "IconTerminal2");
export const IconWorldWww = make(Globe02Icon, "IconWorldWww");
export const IconX = make(Cancel01Icon, "IconX");
