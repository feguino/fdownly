import { useDraggable } from "@dnd-kit/core";
import { CSS } from "@dnd-kit/utilities";

/**
 * DraggableDownloadItem is a component that makes its children draggable within the DnD context.
 * It uses the useDraggable hook from @dnd-kit/core to handle drag events and state.
 */

interface DraggableDownloadItemProps {
  id: string;
  children: React.ReactNode;
  data?: any;
}

export function DraggableDownloadItem({ id, children, data }: DraggableDownloadItemProps) {
  const { attributes, listeners, setNodeRef, transform, isDragging } = useDraggable({
    id: `download-${id}`,
    data: {
      type: "download",
      id,
      data,
    },
  });

  const style = {
    transform: CSS.Translate.toString(transform),
    opacity: isDragging ? 0.5 : undefined,
    cursor: "grab",
  };

  return (
    <div ref={setNodeRef} style={style} {...listeners} {...attributes}>
      {children}
    </div>
  );
}
