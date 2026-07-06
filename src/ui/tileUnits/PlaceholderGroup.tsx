import { bridge } from "@/bridge";
import { mapUi } from "../mapUi";

type PlaceholderGroupProps = {
  draggedUnit: NonNullable<typeof mapUi.draggedUnit>;
  onDrop: (count: number) => void;
};

export function PlaceholderGroup({
  draggedUnit,
  onDrop,
}: PlaceholderGroupProps) {
  async function handleDrop(e: React.MouseEvent) {
    const dropCount = e.ctrlKey
      ? Math.min(5, draggedUnit.carryingCount)
      : e.button === 2
      ? 1
      : draggedUnit.carryingCount;

    await bridge.units.move({
      unitId: draggedUnit.unitId,
      toGroupId: null,
      count: dropCount,
    });

    const remainingCount = draggedUnit.carryingCount - dropCount;
    if (remainingCount > 0) {
      mapUi.startDragging(
        { id: draggedUnit.unitId, count: draggedUnit.totalCount } as any,
        { id: draggedUnit.originalGroupId } as any,
        remainingCount,
      );
    } else {
      mapUi.stopDragging();
    }

    onDrop(dropCount);
  }

  function handleContextMenu(e: React.MouseEvent) {
    e.preventDefault();
    handleDrop(e);
  }

  return (
    <div
      className="relative p-3 rounded-lg border-2 border-dashed border-green-500 bg-green-900/20 hover:bg-green-900/40 cursor-pointer min-w-[100px] min-h-[80px] flex items-center justify-center transition-all"
      onClick={handleDrop}
      onContextMenu={handleContextMenu}
    >
      <span className="text-green-400 text-sm">Drop here for new group</span>
    </div>
  );
}
