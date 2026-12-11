import type {
  FoundItem,
  Garment,
  OutfitProposal,
  OutfitRequest,
  SearchMode,
} from "../types/api";

export const DEMO_INITIAL_GARMENTS: Garment[] = [
  {
    id: "g_01",
    name: "Chamarra denim oversized",
    image_url: "demo://outerwear",
    original_url: "demo://outerwear",
    category: "outerwear",
    colors: ["azul índigo"],
    style_tags: ["streetwear", "editorial"],
    seasons: ["otono", "primavera"],
  },
  {
    id: "g_02",
    name: "Camiseta boxy algodón",
    image_url: "demo://top",
    original_url: "demo://top",
    category: "top",
    colors: ["blanco"],
    style_tags: ["minimalista", "diario"],
    seasons: ["primavera", "verano"],
  },
  {
    id: "g_03",
    name: "Pantalón sastre pinzas",
    image_url: "demo://bottom",
    original_url: "demo://bottom",
    category: "bottom",
    colors: ["carbón"],
    style_tags: ["editorial", "oficina"],
    seasons: ["otono", "invierno"],
  },
  {
    id: "g_04",
    name: "Botín chelsea suela track",
    image_url: "demo://shoes",
    original_url: "demo://shoes",
    category: "shoes",
    colors: ["negro"],
    style_tags: ["urbano", "invierno"],
    seasons: ["otono", "invierno"],
  },
  {
    id: "g_05",
    name: "Camisa popelina rayas",
    image_url: "demo://top-blue",
    original_url: "demo://top-blue",
    category: "top",
    colors: ["azul klein"],
    style_tags: ["oficina", "editorial"],
    seasons: ["primavera", "verano"],
  },
  {
    id: "g_06",
    name: "Bolso tote estructurado",
    image_url: "demo://accessory",
    original_url: "demo://accessory",
    category: "accessory",
    colors: ["negro"],
    style_tags: ["minimalista", "casual"],
    seasons: ["primavera", "otono", "invierno"],
  },
];

export function buildDemoSearchResults(mode: SearchMode, query: string): FoundItem[] {
  if (mode === "link") {
    return [
      {
        title: "Gabardina técnica sastre",
        store: "Atelier Norte",
        price: "$2,190 MXN",
        image_url: "demo://outerwear",
        product_url: query,
        category_hint: "outerwear",
      },
    ];
  }

  return [
    {
      title: mode === "image" ? "Mocasín piel suela track" : `Mocasín track (${query})`,
      store: "Zara",
      price: "$1,299 MXN",
      image_url: "demo://shoes",
      product_url: "https://tienda.wybie.example/mocasin-track",
      category_hint: "shoes",
    },
    {
      title: "Loafer plataforma minimal",
      store: "Massimo Dutti",
      price: "$2,190 MXN",
      image_url: "demo://shoes",
      product_url: "https://tienda.wybie.example/loafer-minimal",
      category_hint: "shoes",
    },
    {
      title: "Bolso bandolera piel mate",
      store: "COS",
      price: "$2,450 MXN",
      image_url: "demo://accessory",
      product_url: "https://tienda.wybie.example/bolso-mate",
      category_hint: "accessory",
    },
  ];
}

export function buildDemoOutfits(
  closet: Garment[],
  request: OutfitRequest,
): OutfitProposal[] {
  const validAnchors = request.anchor_garment_ids.filter((id) =>
    closet.some((g) => g.id === id),
  );
  const others = closet
    .map((g) => g.id)
    .filter((id) => !validAnchors.includes(id));

  const pickIds = (offset: number): string[] => {
    const selected = [...validAnchors];
    for (let i = 0; selected.length < Math.min(3, closet.length) && i < others.length; i += 1) {
      selected.push(others[(offset + i) % others.length]);
    }
    return selected;
  };

  return [
    {
      id: `out_demo_${Date.now()}_1`,
      title: `${request.style.toUpperCase()} ESTRUCTURADO`,
      garment_ids: pickIds(0),
      editorial_note: `Silueta equilibrada para ${request.occasion.toLowerCase()} en ${request.season}: contraste limpio en blanco y tinta negra con acento azul.`,
      palette: ["#FFFFFF", "#0A0A0A", "#0047AB"],
      missing_piece_query: "mocasines suela track negros",
    },
    {
      id: `out_demo_${Date.now()}_2`,
      title: "MONOCROMO DE GALERÍA",
      garment_ids: pickIds(1),
      editorial_note:
        "Capas versátiles construidas únicamente con piezas reales de tu clóset.",
      palette: ["#F7F7F5", "#0A0A0A", "#555552"],
      missing_piece_query: null,
    },
  ];
}
