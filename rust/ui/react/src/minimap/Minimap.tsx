import { useEffect, useState } from "react";
import { BevyStyle, PointerEventData } from "bevy-react/jsx";
import { bevy } from "../bevy";
import { Button } from "../components/Button";
import { OrnateBox } from "../components/OrnateBox";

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
    // The no-op onPointerDown claims PointerCapture for the whole panel, so a
    // click never leaks to the map underneath.
    <OrnateBox style={panelStyle} contentStyle={contentStyle}>
      <node style={innerStyle} onPointerDown={() => {}}>
        <Button
          label="Next turn"
          onClick={() => bevy.game.nextTurn({})}
          style={nextTurnStyle}
        />
        <portal
          target="minimap"
          style={{ width: WIDTH, height: WIDTH / aspect }}
          onPointerDown={pan}
          onPointerMove={pan}
        />
      </node>
    </OrnateBox>
  );
}

const panelStyle: BevyStyle = {
  positionType: "absolute",
  right: 12,
  bottom: 12,
};

const contentStyle: BevyStyle = {
  padding: 6,
};

const innerStyle: BevyStyle = {
  flexDirection: "column",
  gap: 6,
};

const nextTurnStyle: BevyStyle = {
  height: 28,
};
