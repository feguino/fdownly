import { useState, useCallback } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  Download,
  Plus,
  ListTodo,
  MoreHorizontal,
  Edit,
  Palette,
  Trash2,
  Play,
  Pause,
  Clock,
} from "@/components/ui/icons";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useQueueStore, useQueuesArray, DEFAULT_QUEUE_ID, translateQueueName } from "@/stores/queues";
import { deleteQueue } from "@/lib/app-actions";
import { QueueDialog } from "@/components/dialogs/QueueDialog";
import { DroppableSidebarItem } from "@/components/dnd/DroppableSidebarItem";
import { useQueueSchedules, formatTimeUntil } from "@/hooks/useQueueSchedules";
import type { Queue } from "@/types";
import { showDownloadsWorkspace, useExtractionStore } from "@/stores/extraction";
import { useSidebarCounts } from "@/lib/sidebar-counts";
import { QueueIcon } from "@/components/queues/QueueIcon";
import { SidebarSectionHeader } from "./SidebarSection";
import { COUNT, ROW_COUNT, ROW_MENU, SUB_ICON, addItemClass, subItemClass } from "./sidebar-styles";

export function QueueList() {
  const counts = useSidebarCounts();
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(true);
  const [editingQueue, setEditingQueue] = useState<Queue | null>(null);
  const [showQueueDialog, setShowQueueDialog] = useState(false);
  const queues = useQueuesArray();
  const { selectedQueueId, setSelectedQueue } = useQueueStore();
  const { schedules } = useQueueSchedules();
  const inDownloads = useExtractionStore((s) => s.workspace === "downloads");

  const handleAddQueue = useCallback(() => {
    setEditingQueue(null);
    setShowQueueDialog(true);
  }, []);

  const handleEditQueue = useCallback((queue: Queue) => {
    setEditingQueue(queue);
    setShowQueueDialog(true);
  }, []);

  const handleDeleteQueue = useCallback((queue: Queue) => {
    if (queue.id !== DEFAULT_QUEUE_ID) {
      void deleteQueue(queue.id);
    }
  }, []);

  const handleStartQueue = useCallback(async (queue: Queue) => {
    try {
      await invoke('start_queue', { id: queue.id });
      toast.success(t('toasts.queueStarted', { name: translateQueueName(queue.name) }));
    } catch (error) {
      console.error('Failed to start queue:', error);
      toast.error(t('toasts.queueStartFailed'));
    }
  }, [t]);

  const handlePauseQueue = useCallback(async (queue: Queue) => {
    try {
      await invoke('stop_queue', { id: queue.id });
      toast.success(t('toasts.queueStopped', { name: translateQueueName(queue.name) }));
    } catch (error) {
      console.error('Failed to stop queue:', error);
      toast.error(t('toasts.queueStopFailed'));
    }
  }, [t]);

  return (
    <>
      <div>
        {/* Header */}
        <SidebarSectionHeader icon={ListTodo} label={t('sidebar.queues')} expanded={expanded} onToggle={() => setExpanded(!expanded)} />

        {/* Queue Items */}
        <AnimatePresence initial={false}>
          {expanded && (
            <motion.div
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.2 }}
              className="overflow-hidden"
            >
              <div className="mt-0.5 space-y-0.5">
                {/* All Downloads */}
                <div
                  onClick={() => { setSelectedQueue(null); showDownloadsWorkspace(); }}
                  className={subItemClass(inDownloads && selectedQueueId === null)}
                >
                  <Download className={SUB_ICON} />
                  <span className="truncate flex-1">{t('sidebar.allDownloads')}</span>
                  <span className={COUNT}>{counts.total}</span>
                </div>

                {/* Individual Queues */}
                {queues.map((queue) => (
                  <DroppableSidebarItem key={queue.id} id={queue.id} type="queue">
                    <QueueItem
                      count={counts.byQueue.get(queue.id) ?? 0}
                      queue={queue}
                      isSelected={inDownloads && selectedQueueId === queue.id}
                      isDefault={queue.id === DEFAULT_QUEUE_ID}
                      secondsUntilStart={schedules.get(queue.id)}
                      onClick={() => { setSelectedQueue(queue.id); showDownloadsWorkspace(); }}
                      onEdit={() => handleEditQueue(queue)}
                      onDelete={() => handleDeleteQueue(queue)}
                      onStart={() => handleStartQueue(queue)}
                      onPause={() => handlePauseQueue(queue)}
                    />
                  </DroppableSidebarItem>
                ))}

                {/* Add Queue Button */}
                <button type="button" className={addItemClass} onClick={handleAddQueue}>
                  <Plus className="h-3.5 w-3.5 shrink-0" />
                  {t('queues.addQueue')}
                </button>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Queue Dialog */}
      <QueueDialog
        open={showQueueDialog}
        onOpenChange={setShowQueueDialog}
        editQueue={editingQueue}
      />
    </>
  );
}

interface QueueItemProps {
  count: number;
  queue: Queue;
  isSelected?: boolean;
  isDefault?: boolean;
  secondsUntilStart?: number | null;
  onClick?: () => void;
  onEdit?: () => void;
  onDelete?: () => void;
  onStart?: () => void;
  onPause?: () => void;
}

function QueueItem({
  count,
  queue,
  isSelected,
  isDefault,
  secondsUntilStart,
  onClick,
  onEdit,
  onDelete,
  onStart,
  onPause,
}: QueueItemProps) {
  const { t } = useTranslation();
  const timeUntil = formatTimeUntil(secondsUntilStart);

  const renderMenuItems = (isDropdown: boolean) => {
    const MenuItem = isDropdown ? DropdownMenuItem : ContextMenuItem;
    const MenuSeparator = isDropdown ? DropdownMenuSeparator : ContextMenuSeparator;

    return (
      <>
        <MenuItem onClick={(e) => { e.stopPropagation(); onStart?.(); }}>
          <Play className="h-4 w-4 mr-2" />
          {t('queues.startAll')}
        </MenuItem>
        <MenuItem onClick={(e) => { e.stopPropagation(); onPause?.(); }}>
          <Pause className="h-4 w-4 mr-2" />
          {t('queues.pauseAll')}
        </MenuItem>
        <MenuSeparator />
        <MenuItem onClick={(e) => { e.stopPropagation(); onEdit?.(); }}>
          <Edit className="h-4 w-4 mr-2" />
          {t('queues.editQueue')}
        </MenuItem>
        <MenuItem onClick={(e) => { e.stopPropagation(); onEdit?.(); }}>
          <Palette className="h-4 w-4 mr-2" />
          {t('queues.changeColor')}
        </MenuItem>
        {!isDefault && (
          <>
            <MenuSeparator />
            <MenuItem
              className="text-destructive focus:text-destructive"
              onClick={(e) => { e.stopPropagation(); onDelete?.(); }}
            >
              <Trash2 className="h-4 w-4 mr-2" />
              {t('queues.deleteQueue')}
            </MenuItem>
          </>
        )}
      </>
    );
  };

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          onClick={onClick}
          className={subItemClass(isSelected)}
        >
          <QueueIcon icon={queue.icon} color={queue.color} />

          {/* Name */}
          <span className="truncate flex-1">{translateQueueName(queue.name)}</span>

          {/* Scheduled start countdown */}
          {timeUntil && (
            <span className="flex items-center gap-1 text-[10px] text-muted-foreground bg-muted/50 px-1.5 py-0.5 rounded" title={t('queues.timeUntilStart')}>
              <Clock className="h-3 w-3" />
              {timeUntil}
            </span>
          )}

          <span className={ROW_COUNT}>{count}</span>

          {/* More menu, over the count */}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className={ROW_MENU}
                onClick={(e) => e.stopPropagation()}
              >
                <MoreHorizontal className="h-3 w-3" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {renderMenuItems(true)}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        {renderMenuItems(false)}
      </ContextMenuContent>
    </ContextMenu>
  );
}
