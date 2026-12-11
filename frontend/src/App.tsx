import { PenTool, Box, Layers, Bot, Sparkles } from "lucide-react";

export function App() {
  return (
    <main className="min-h-screen bg-[#FAFAF9] text-[#1A1A1A] antialiased">
      {/* Navbar */}
      <nav className="border-b-4 border-[#1A1A1A] bg-[#FFD54F] sticky top-0 z-50">
        <div className="max-w-6xl mx-auto px-6 py-4 flex items-center justify-between">
          <h1 className="text-3xl font-extrabold tracking-wide uppercase">WYBIE</h1>
          <ul className="hidden md:flex items-center gap-8 font-mono text-sm">
            <li><a href="#features" className="border-b-2 border-transparent hover:border-[#0066FF] hover:text-[#0066FF] transition-all">Features</a></li>
            <li><a href="#how-it-works" className="border-b-2 border-transparent hover:border-[#FF6B6B] hover:text-[#FF6B6B] transition-all">Cómo Funciona</a></li>
            <li><a href="#contact" className="border-b-2 border-transparent hover:border-[#A8E6CF] hover:text-[#A8E6CF] transition-all">Contacto</a></li>
          </ul>
          <button className="bg-[#0066FF] text-white px-6 py-2 font-mono font-bold border-4 border-[#1A1A1A] hover:shadow-[4px_4px_0_0_rgba(0,0,0,1)] transition-all">
            Empezar Ahora →
          </button>
        </div>
      </nav>

      {/* Hero Section */}
      <section className="border-b-4 border-[#1A1A1A] bg-white px-6 py-20 lg:py-32">
        <div className="max-w-6xl mx-auto grid lg:grid-cols-2 gap-12 items-center">
          <div>
            <h2 className="text-5xl lg:text-7xl font-extrabold tracking-tighter leading-[0.9] mb-6">
              Tu Clóset<br />
              <span className="bg-[#FFD54F] px-3 text-transparent bg-clip-text">Virtual</span><br />
              Multiagente
            </h2>
            <p className="text-xl lg:text-2xl font-mono leading-relaxed border-l-8 border-[#0066FF] pl-6 py-2 mb-8 max-w-lg">
              WYBIE es tu asistente personal de inteligencia artificial para organizar, combinar y gestionar tu estilo de forma inteligente.
            </p>
            <div className="flex flex-col sm:flex-row gap-4">
              <a href="#features" className="bg-[#FF6B6B] text-white px-8 py-4 font-mono font-bold text-lg border-4 border-[#1A1A1A] hover:shadow-[4px_4px_0_0_rgba(0,0,0,1)] transition-all text-center">
                Explorar Features
              </a>
              <a href="#contact" className="bg-white text-[#1A1A1A] px-8 py-4 font-mono font-bold text-lg border-4 border-[#1A1A1A] hover:bg-[#A8E6CF] transition-all text-center">
                Contactar Ahora
              </a>
            </div>
          </div>
          <div className="relative">
            <div className="bg-[#A8E6CF] border-4 border-[#1A1A1A] p-8 rounded-none transform rotate-3 shadow-[8px_8px_0_0_rgba(0,0,0,1)]">
              <div className="text-center">
                <Bot className="w-20 h-20 mx-auto mb-4 text-[#0066FF]" />
                <p className="font-mono font-bold text-lg">
                  🤖 Tu IA Estilo<br />Listo para trabajar
                </p>
              </div>
            </div>
            <div className="absolute -bottom-8 -right-8 bg-[#FFD54F] border-4 border-[#1A1A1A] p-6 shadow-[8px_8px_0_0_rgba(0,0,0,1)] rotate-[-3deg]">
              <Sparkles className="w-12 h-12 text-[#1A1A1A]" />
            </div>
          </div>
        </div>
      </section>

      {/* Features Grid */}
      <section id="features" className="border-b-4 border-[#1A1A1A] bg-[#E8F4F8] px-6 py-20">
        <div className="max-w-6xl mx-auto">
          <h3 className="text-4xl font-extrabold tracking-wide text-center mb-12">
            Características Principales
          </h3>
          <div className="grid md:grid-cols-3 gap-8">
            {/* Feature 1 */}
            <div className="bg-white border-4 border-[#1A1A1A] p-8 shadow-[6px_6px_0_0_rgba(0,0,0,1)] hover:translate-y-2 hover:shadow-none transition-all">
              <PenTool className="w-12 h-12 mx-auto mb-4 text-[#FF6B6B]" />
              <h4 className="text-xl font-extrabold text-center mb-3">
                Gestión de Outfits
              </h4>
              <p className="font-mono text-center text-sm leading-relaxed">
                WYBIE organiza tu closet virtual, sugiriendo combinaciones perfectas para cada ocasión y clima.
              </p>
            </div>

            {/* Feature 2 */}
            <div className="bg-white border-4 border-[#1A1A1A] p-8 shadow-[6px_6px_0_0_rgba(0,0,0,1)] hover:translate-y-2 hover:shadow-none transition-all">
              <Box className="w-12 h-12 mx-auto mb-4 text-[#A8E6CF]" />
              <h4 className="text-xl font-extrabold text-center mb-3">
                Análisis de Estilo
              </h4>
              <p className="font-mono text-center text-sm leading-relaxed">
                Aprende a combinar piezas creando un estilo único y coherente que refleje tu personalidad.
              </p>
            </div>

            {/* Feature 3 */}
            <div className="bg-white border-4 border-[#1A1A1A] p-8 shadow-[6px_6px_0_0_rgba(0,0,0,1)] hover:translate-y-2 hover:shadow-none transition-all">
              <Layers className="w-12 h-12 mx-auto mb-4 text-[#0066FF]" />
              <h4 className="text-xl font-extrabold text-center mb-3">
                Recomendaciones Inteligentes
              </h4>
              <p className="font-mono text-center text-sm leading-relaxed">
                Nuestra IA analiza tendencias, clima y eventos para darte las mejores recomendaciones personalizadas.
              </p>
            </div>
          </div>
        </div>
      </section>

      {/* How It Works */}
      <section id="how-it-works" className="border-b-4 border-[#1A1A1A] bg-white px-6 py-20">
        <div className="max-w-6xl mx-auto">
          <h3 className="text-4xl font-extrabold tracking-wide text-center mb-12">
            ¿Cómo Funciona?
          </h3>
          <div className="grid md:grid-cols-3 gap-8 text-center">
            {/* Step 1 */}
            <div className="relative">
              <div className="bg-[#0066FF] border-4 border-[#1A1A1A] w-24 h-24 mx-auto flex items-center justify-center text-white font-extrabold text-xl rounded-full shadow-[6px_6px_0_0_rgba(0,0,0,1)]">
                1
              </div>
              <p className="mt-4 font-mono font-bold text-lg">Importa</p>
              <p className="font-mono text-sm leading-relaxed px-4">
                Sube fotos de tu ropa o selecciona desde nuestro catálogo.
              </p>
            </div>

            {/* Step 2 */}
            <div className="relative">
              <div className="bg-[#FFD54F] border-4 border-[#1A1A1A] w-24 h-24 mx-auto flex items-center justify-center text-black font-extrabold text-xl rounded-full shadow-[6px_6px_0_0_rgba(0,0,0,1)]">
                2
              </div>
              <p className="mt-4 font-mono font-bold text-lg">Analiza</p>
              <p className="font-mono text-sm leading-relaxed px-4">
                Nuestra IA categoriza y aprende de tus preferencias.
              </p>
            </div>

            {/* Step 3 */}
            <div className="relative">
              <div className="bg-[#A8E6CF] border-4 border-[#1A1A1A] w-24 h-24 mx-auto flex items-center justify-center text-black font-extrabold text-xl rounded-full shadow-[6px_6px_0_0_rgba(0,0,0,1)]">
                3
              </div>
              <p className="mt-4 font-mono font-bold text-lg">Combinar</p>
              <p className="font-mono text-sm leading-relaxed px-4">
                Recibe recomendaciones de outfits perfectos para cada día.
              </p>
            </div>
          </div>
        </div>
      </section>

      {/* CTA Section */}
      <section className="border-b-4 border-[#1A1A1A] bg-[#FFD54F] px-6 py-20">
        <div className="max-w-4xl mx-auto text-center">
          <h3 className="text-4xl lg:text-5xl font-extrabold tracking-wide mb-6">
            ¿Listo para revolucionar tu estilo?
          </h3>
          <p className="font-mono text-xl mb-8 max-w-2xl mx-auto px-4">
            Únete a la revolución de la moda inteligente y deja que WYBIE te ayude a expresarte mejor.
          </p>
          <div className="flex flex-col sm:flex-row gap-4 justify-center">
            <a href="#contact" className="bg-[#1A1A1A] text-white px-10 py-5 font-mono font-bold text-lg border-4 border-[#1A1A1A] hover:shadow-[4px_4px_0_0_rgba(0,0,0,1)] transition-all">
              Solicitar Acceso Anticipado
            </a>
          </div>
        </div>
      </section>

      {/* Footer */}
      <footer id="contact" className="bg-[#1A1A1A] text-white px-6 py-12">
        <div className="max-w-6xl mx-auto grid md:grid-cols-4 gap-8">
          <div className="md:col-span-2">
            <h4 className="text-2xl font-extrabold mb-4">WYBIE</h4>
            <p className="font-mono text-sm max-w-md">
              Tu asistente personal de IA para la moda inteligente. Organiza, combina y exprésate con estilo.
            </p>
          </div>
          
          <div>
            <h5 className="font-bold mb-4 border-b-2 border-[#FFD54F] inline-block px-2">Enlaces</h5>
            <ul className="font-mono text-sm space-y-2">
              <li><a href="#features" className="hover:text-[#FFD54F] transition-colors">Features</a></li>
              <li><a href="#how-it-works" className="hover:text-[#FFD54F] transition-colors">Cómo Funciona</a></li>
              <li><a href="#contact" className="hover:text-[#FFD54F] transition-colors">Contacto</a></li>
            </ul>
          </div>

          <div>
            <h5 className="font-bold mb-4 border-b-2 border-[#A8E6CF] inline-block px-2">Síguenos</h5>
            <div className="flex gap-4 font-mono text-sm">
              <a href="#" className="hover:text-[#FFD54F] transition-colors" aria-label="Twitter">
                🐦
              </a>
              <a href="#" className="hover:text-[#FFD54F] transition-colors" aria-label="Instagram">
                📷
              </a>
              <a href="#" className="hover:text-[#FFD54F] transition-colors" aria-label="LinkedIn">
                💼
              </a>
            </div>
          </div>
        </div>

        <div className="max-w-6xl mx-auto mt-12 pt-8 border-t-4 border-[#FFD54F] flex flex-col md:flex-row justify-between items-center gap-4">
          <p className="font-mono text-sm text-center md:text-left">
            © 2026 WYBIE. Todos los derechos reservados.
          </p>
          <div className="flex gap-6 font-mono text-sm justify-center md:justify-end">
            <span><a href="#" className="hover:text-[#FFD54F] transition-colors">Privacy</a></span>
            <span><a href="#" className="hover:text-[#FFD54F] transition-colors">Terms</a></span>
          </div>
        </div>
      </footer>
    </main>
  );
}
