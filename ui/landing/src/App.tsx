import React from 'react';
import './App.css';
import Header from './components/Header';
import Hero from './components/Hero';
import Features from './components/Features';
import AiAssistants from './components/AiAssistants';
import OpenSource from './components/OpenSource';
import HowItWorks from './components/HowItWorks';
import Pricing from './components/Pricing';
import Stats from './components/Stats';
import Footer from './components/Footer';

function App() {
  return (
    <div className="App">
      <Header />
      <Hero />
      <Features />
      <AiAssistants />
      <OpenSource />
      <HowItWorks />
      <Pricing />
      <Stats />
      <Footer />
    </div>
  );
}

export default App;