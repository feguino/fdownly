import type { ReactNode } from "react";
import { motion } from "framer-motion";
import type { AppIcon } from "@/components/ui/icons";

/**
 * The empty-workspace look, shared by the welcome screen, Link Collector and
 * Unpack tasks: a large round icon with optional badges, title, text, actions
 * and a tip.
 */
export function WorkspaceEmptyState({
  icon: Icon,
  badgeIcon: Badge,
  cornerIcon: Corner,
  title,
  description,
  actions,
  tip,
}: {
  icon: AppIcon;
  /** Small green badge at the lower right. */
  badgeIcon?: AppIcon;
  /** Small blue badge at the upper left. */
  cornerIcon?: AppIcon;
  title: string;
  description: ReactNode;
  actions?: ReactNode;
  tip?: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-center justify-center overflow-auto">
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.4 }}
        className="max-w-md px-4 py-8 text-center"
      >
        <motion.div
          initial={{ scale: 0 }}
          animate={{ scale: 1 }}
          transition={{ delay: 0.1, type: "spring", stiffness: 200 }}
          className="relative mx-auto mb-8 inline-flex items-center justify-center"
        >
          <div className="flex h-28 w-28 items-center justify-center rounded-full bg-gradient-to-br from-primary/20 to-primary/5 shadow-inner">
            <Icon className="h-14 w-14 text-primary" />
          </div>
          {Badge && (
            <motion.div
              className="absolute -bottom-1 -right-1 flex h-11 w-11 items-center justify-center rounded-full border-2 border-background bg-gradient-to-br from-green-500/20 to-green-500/5 shadow-sm"
              initial={{ scale: 0 }}
              animate={{ scale: 1 }}
              transition={{ delay: 0.3, type: "spring" }}
            >
              <Badge className="h-5 w-5 text-success" />
            </motion.div>
          )}
          {Corner && (
            <motion.div
              className="absolute -left-1 -top-1 flex h-9 w-9 items-center justify-center rounded-full border-2 border-background bg-gradient-to-br from-blue-500/20 to-blue-500/5 shadow-sm"
              initial={{ scale: 0 }}
              animate={{ scale: 1 }}
              transition={{ delay: 0.4, type: "spring" }}
            >
              <Corner className="h-4 w-4 text-primary" />
            </motion.div>
          )}
        </motion.div>

        <h2 className="mb-2 text-2xl font-semibold">{title}</h2>
        <p className="mb-8 text-muted-foreground">{description}</p>

        {actions && (
          <div className="flex flex-col items-center justify-center gap-3 sm:flex-row">{actions}</div>
        )}

        {tip && (
          <motion.p
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ delay: 0.5 }}
            className="mt-8 text-xs text-muted-foreground"
          >
            {tip}
          </motion.p>
        )}
      </motion.div>
    </div>
  );
}
