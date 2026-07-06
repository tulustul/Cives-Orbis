import { bridge } from "@/bridge";
import { mapUi } from "../mapUi";
import { UnitIcon } from "./UnitIcon";
import { UnitGroupChanneled } from "@/shared";

type UnitGroupProps = {
  group: UnitGroupChanneled;
  isSelected: boolean;
  onDrop: (count: number) => void;
};

export function UnitGroup({ group, isSelected, onDrop }: UnitGroupProps) {
  const draggedUnit = mapUi.draggedUnit;
  const isValidDropTarget =
    draggedUnit && group.id !== draggedUnit.originalGroupId;

  async function handleDrop(e: React.MouseEvent) {
    if (!draggedUnit || !isValidDropTarget) return;

    const dropCount = e.ctrlKey
      ? Math.min(5, draggedUnit.carryingCount)
      : e.button === 2
      ? 1
      : draggedUnit.carryingCount;

    await bridge.units.move({
      unitId: draggedUnit.unitId,
      toGroupId: group.id,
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
    if (draggedUnit) {
      handleDrop(e);
    }
  }
  const handleGroupClick = (e: React.MouseEvent) => {
    if (draggedUnit && isValidDropTarget) {
      handleDrop(e);
    } else if (
      e.target === e.currentTarget ||
      (e.target as HTMLElement).closest(".group-header")
    ) {
      mapUi.selectUnit(group.id);
    }
  };

  return (
    <div
      className={`
        relative p-3 rounded-t-lg border-2 border-b-0 transition-all cursor-pointer
        ${
          isValidDropTarget
            ? "border-green-500 bg-green-900/30 hover:bg-green-900/50"
            : "border-gray-600 bg-gray-800/50 hover:border-gray-500 hover:bg-gray-800/70"
        }
      `}
      onClick={handleGroupClick}
      onContextMenu={handleContextMenu}
    >
      <div className="flex gap-1 flex-wrap">
        {group.units.map((unit) => (
          <UnitIcon
            key={unit.id}
            group={group}
            unit={unit}
            isSelected={isSelected}
          />
        ))}
        {isSelected && (
          <div className="bg-green-700 w-full h-2 absolute bottom-0 left-0" />
        )}
      </div>
    </div>
  );
}
