import { motion } from "framer-motion";
import { Download, FolderDown, Link, Zap } from "@/components/ui/icons";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useUIStore } from "@/stores/ui";
import { WorkspaceEmptyState } from "@/components/layout/WorkspaceEmptyState";

interface EmptyStateProps {
  hasAnyDownloads: boolean;
}
/**
 * EmptyState is a component that displays an empty state message when there are no downloads or when no downloads match the current filter.
 * It provides actions for adding a new download or importing links, and shows a tip for the user.
 * @param param0 - An object containing the hasAnyDownloads boolean property.
 * @param hasAnyDownloads - A boolean indicating whether there are any downloads in the application.
 * @returns A React component representing the empty state of the downloads section.
 */

export function EmptyState({ hasAnyDownloads }: EmptyStateProps) {
  const { setShowNewDownloadDialog, setShowBatchImportDialog } = useUIStore();
  const { t } = useTranslation();

  if (hasAnyDownloads) {
    // Has downloads but none match current filter
    return (
      <div className="flex flex-col items-center justify-center h-full text-muted-foreground">
        <motion.div
          initial={{ opacity: 0, scale: 0.9 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.3 }}
          className="text-center"
        >
          <Download className="h-12 w-12 mx-auto mb-4 opacity-50" />
          <p className="text-lg font-medium">{t('downloads.empty.noMatch.title')}</p>
          <p className="text-sm mt-1">
            {t('downloads.empty.noMatch.hint')}
          </p>
        </motion.div>
      </div>
    );
  }

  // No downloads at all: the welcome screen
  return (
    <WorkspaceEmptyState
      icon={Download}
      badgeIcon={Link}
      cornerIcon={Zap}
      title={t('welcome.title')}
      description={t('welcome.subtitle')}
      actions={
        <>
          <Button onClick={() => setShowNewDownloadDialog(true)} size="lg" className="gap-2 w-full sm:w-auto">
            <Download className="h-4 w-4" />
            {t('welcome.addDownload')}
          </Button>
          <Button
            variant="outline"
            size="lg"
            onClick={() => setShowBatchImportDialog(true)}
            className="gap-2 w-full sm:w-auto"
          >
            <FolderDown className="h-4 w-4" />
            {t('welcome.importLinks')}
          </Button>
        </>
      }
      tip={t('welcome.tip')}
    />
  );
}
