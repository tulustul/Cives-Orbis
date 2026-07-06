import { useObservable } from "@/utils";
import { mapUi } from "@/ui/mapUi";
import { useState } from "react";
import { PlaceholderGroup } from "./PlaceholderGroup";
import { UnitGroup } from "./UnitGroup";

export function TileUnits() {
  const tile = useObservable(mapUi.clickedTileDetails$);
  const selectedGroup = useObservable(mapUi.selectedUnit$);
  const draggedUnit = useObservable(mapUi.draggedUnit$);
  const [dropCounter, setDropCounter] = useState(0);

  if (!tile) {
    return null;
  }

  const showPlaceholder =
    draggedUnit &&
    tile.unitGroups.some((g) => g.id === draggedUnit.originalGroupId);

  if (!tile.unitGroups.length && !showPlaceholder) {
    return null;
  }

  return (
    <div className="px-3 pb-0 pointer-events-auto">
      <div className="flex gap-3 flex-wrap">
        {tile.unitGroups.map((group) => (
          <UnitGroup
            key={group.id}
            group={group}
            isSelected={selectedGroup?.id === group.id}
            onDrop={setDropCounter}
          />
        ))}
        {showPlaceholder && (
          <PlaceholderGroup draggedUnit={draggedUnit} onDrop={setDropCounter} />
        )}
      </div>
    </div>
  );
}
