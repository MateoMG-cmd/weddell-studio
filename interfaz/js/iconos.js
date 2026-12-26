// Iconos de trazo (24x24) y el símbolo de la marca.
const SVG = "http://www.w3.org/2000/svg";

const TRAZOS = {
  inicio: "M4 11.5 12 4l8 7.5M6 10v10h12V10M10 20v-6h4v6",
  voz: "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4",
  proyectos: "M12 6.500C10 5 7 4.500 4 5v13c3-.500 6 0 8 1.500 2-1.500 5-2 8-1.500V5c-3-.500-6 0-8 1.500zM12 6.500v13",
  volver: "M19 12H5M11 6l-6 6 6 6",
  bajar: "M12 5v11M7 11l5 5 5-5M5 20h14",
  puntos: "M5 11a1 1 0 1 0 .100 0zM12 11a1 1 0 1 0 .100 0zM19 11a1 1 0 1 0 .100 0z",
  voces: "M9 5a3 3 0 1 0 .100 0zM3.500 20c.500-3.500 2.700-5.500 5.600-5.500s5 2 5.500 5.500M16 5.500a3 3 0 0 1 0 5.500M17.500 14.800c1.700.700 2.700 2.500 3 5.200",
  ia: "M7 7h10v10H7zM10 10h4v4h-4zM10 4v3M14 4v3M10 17v3M14 17v3M4 10h3M4 14h3M17 10h3M17 14h3",
  clonar: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M8.5 21h7",
  transcribir: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6",
  traducir: "M3 6h10M8 4v2M11 6c-1 4-4 7-7 8M6 9c1 2 3 4 6 5M12 20l4.5-10L21 20M13.7 17h5.600",
  doblar: "M3 5h13v10H3zM16 8.5 21 6v8l-5-2.500M6 19v2M10 18v3M14 19v2",
  imagen: "M4 4h16v16H4zM4 16l4.500-4.500 4 4 3-3L20 17M15 9.200a.8.8 0 1 0 .100 0",
  video: "M3 5h18v14H3zM10 9v6l5-3z",
  biblioteca: "M5 4v16M10 4v16M14.500 5l4.500 14.500",
  archivos: "M3 6h6l2 2.500h10V19H3z",
  ajustes: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.500v5M9 14.500v5",
  descargar: "M12 4v11M7 10.500l5 5 5-5M5 20h14",
  pausa: "M9 5v14M15 5v14",
  reproducir: "M8 5v14l11-7z",
  bien: "M5 12.500 10 17l9-10",
  justo: "M4 14c2.500-4 5-4 8-2s5.500 2 8-2",
  lento: "M12 4a8 8 0 1 0 .100 0zM12 8v4l3 2",
  no: "M6 6l12 12M18 6 6 18",
  info: "M12 3a9 9 0 1 0 .100 0zM12 11v6M12 7.500v.500",
  alerta: "M12 4 2.500 20h19zM12 10v4.500M12 17.500v.500",
  editar: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3",
  copiar: "M9 9h11v11H9zM15 5H4v11",
  carpeta: "M3 6h6l2 2.500h10V19H3z",
  borrar: "M4 7h16M9 7V4h6v3M6.500 7l1 13h9l1-13M10 11v5M14 11v5",
  mas: "M12 5v14M5 12h14",
  buscar: "M10.500 4a6.500 6.500 0 1 0 .100 0zM15.500 15.500 20 20",
  abrir: "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6",
  nube: "M7 18a4 4 0 0 1-.500-8 5.500 5.500 0 0 1 10.700-1A4.500 4.500 0 0 1 17 18z",
  tarjeta: "M3 7h18v10H3zM6 17v3M10 17v3M14.500 10a2 2 0 1 0 .100 0M7 11h3",
  memoria: "M3 8h18v8H3zM7 8v5M11 8v5M15 8v5M6 16v2M18 16v2",
  chip: "M7 7h10v10H7zM10 10h4v4h-4zM10 4v3M14 4v3M10 17v3M14 17v3M4 10h3M4 14h3M17 10h3M17 14h3",
  panel: "M4 5h16v14H4zM9.5 5v14",
  repetir: "M5 12a7 7 0 1 0 2.050-4.950M5 4v4h4",
  subir: "M12 16V5M7 10l5-5 5 5M5 20h14",
  desplegar: "M6 9.500l6 6 6-6",
  estrella: "M12 3.500l2.600 5.300 5.900.900-4.300 4.100 1 5.800-5.200-2.700-5.200 2.700 1-5.800L3.500 9.700l5.900-.9z",
  disco: "M4 5h16v14H4zM4 14h16M16 16.500h1",
};

function nodo(etiqueta, atributos) {
  const n = document.createElementNS(SVG, etiqueta);
  for (const [k, v] of Object.entries(atributos)) n.setAttribute(k, v);
  return n;
}

export function icono(nombre, clase = "") {
  const svg = nodo("svg", {
    viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "1.75",
    "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true", focusable: "false", class: `icono ${clase}`.trim(),
  });
  svg.append(nodo("path", { d: TRAZOS[nombre] || TRAZOS.info }));
  return svg;
}

// La foca sobre verde; el icono de la app usa la misma sobre naranja.
export function logo() {
  const img = document.createElement("img");
  img.src = "img/logo.svg";
  img.alt = "";
  img.width = img.height = 44;
  return img;
}
