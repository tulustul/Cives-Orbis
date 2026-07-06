import { useEffect, useState } from "react";
import { BevyStyle, PointerEventData } from "bevy-react/jsx";
import { bevy } from "../bevy";

const WIDTH = 280;
/** Placeholder until the map aspect arrives from Bevy. */
const DEFAULT_ASPECT = 2;

export function Minimap() {
  const [aspect, setAspect] = useState(DEFAULT_ASPECT);

  useEffect(() => {
    let mounted = true;
    bevy.minimap.getInfo().then(({ aspect }) => {
      if (mounted) setAspect(aspect);
    });
    return () => {
      mounted = false;
    };
  }, []);

  const pan = (e: PointerEventData) => {
    if (e.button === 0) {
      bevy.minimap.pan({ x: e.x, y: e.y });
    }
  };

  return (
    <node style={panelStyle}>
      <portal
        target="minimap"
        style={{ width: WIDTH, height: WIDTH / aspect }}
        onPointerDown={pan}
        onPointerMove={pan}
      />
    </node>
  );
}

const panelStyle: BevyStyle = {
  positionType: "absolute",
  right: 12,
  bottom: 12,
  padding: 6,
  borderRadius: 8,
  backgroundColor: "#1e1e2ef2",
};
