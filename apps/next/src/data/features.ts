/**
 * Features shown on the home page and in the docs. The text is in the
 * `home.features.items` messages (src/i18n/messages).
 */

import {
  IconBolt,
  IconGauge,
  IconList,
  IconRefresh,
  IconCalendarEvent,
  IconFolders,
  IconLock,
  IconPalette,
  IconTerminal2,
  IconPuzzle,
} from "@/components/icons";
import type { ComponentType } from "react";
import { getMessages, type Locale, type Messages } from "@/i18n";

/** The app's file-type tile colours (`.tile-*` in globals.css). */
export type TileTone = "amber" | "blue" | "violet" | "teal" | "red" | "slate";

type FeatureKey = keyof Messages["home"]["features"]["items"];

export interface Feature {
  icon: ComponentType<{ className?: string }>;
  tone: TileTone;
  title: string;
  description: string;
}

const featureList: { key: FeatureKey; icon: Feature["icon"]; tone: TileTone }[] = [
  { key: "segments", icon: IconBolt, tone: "blue" },
  { key: "bandwidth", icon: IconGauge, tone: "blue" },
  { key: "organize", icon: IconList, tone: "amber" },
  { key: "resume", icon: IconRefresh, tone: "teal" },
  { key: "schedules", icon: IconCalendarEvent, tone: "blue" },
  { key: "queues", icon: IconFolders, tone: "violet" },
  { key: "signIns", icon: IconLock, tone: "slate" },
  { key: "views", icon: IconPalette, tone: "red" },
  { key: "cli", icon: IconTerminal2, tone: "slate" },
  { key: "extension", icon: IconPuzzle, tone: "blue" },
];

export function getFeatures(locale: Locale): Feature[] {
  const items = getMessages(locale).home.features.items;
  return featureList.map(({ key, icon, tone }) => ({
    icon,
    tone,
    title: items[key].title,
    description: items[key].body,
  }));
}

/** The English features, for the English-only docs. */
export const features = getFeatures("en");
