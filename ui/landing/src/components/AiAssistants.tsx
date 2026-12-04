import React from 'react';
import './AiAssistants.css';
import { BotIcon, KeyIcon, BarChartIcon, ArrowRightIcon } from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';

const CLIENTS = ['Claude', 'Claude Code', 'Cursor', 'VS Code'];

const AiAssistants: React.FC = () => {
  const dashboard = getDashboardUrl().replace(/\/+$/, '');

  return (
    <section id="ai" className="ai section">
      <div className="container">
        <div className="ai-content">
          <div className="ai-text">
            <span className="section-eyebrow">AI assistants</span>
            <h2 className="section-title">Manage your links by asking</h2>
            <p className="section-subtitle">
              Shortas has a remote MCP server, so Claude, Cursor, VS Code and other AI assistants can
              create, update, search and analyze your short links for you.
            </p>

            <div className="ai-features">
              <div className="ai-feature">
                <div className="ai-icon"><BotIcon width={20} height={20} /></div>
                <div className="ai-feature-content">
                  <h3>Links and rules in plain words</h3>
                  <p>Shorten URLs one at a time or a hundred at once, change destinations, and set up conditional rules and A/B splits.</p>
                </div>
              </div>

              <div className="ai-feature">
                <div className="ai-icon"><BarChartIcon width={20} height={20} /></div>
                <div className="ai-feature-content">
                  <h3>Answers from your analytics</h3>
                  <p>Ask which links did best this month, where the clicks came from, or how your conversions are doing.</p>
                </div>
              </div>

              <div className="ai-feature">
                <div className="ai-icon"><KeyIcon width={20} height={20} /></div>
                <div className="ai-feature-content">
                  <h3>Your account, your limits</h3>
                  <p>Sign in with your Shortas account: no API keys. The assistant can do only what you can, within your role and plan.</p>
                </div>
              </div>
            </div>

            <div className="ai-actions">
              <a href={`${dashboard}/ai`} className="btn btn-primary">
                Connect an assistant
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href="https://shortas.work/api/mcp" target="_blank" rel="noopener noreferrer" className="btn btn-secondary">
                Read the guide
              </a>
            </div>
            <p className="ai-plan-note">Included in the Pro plan.</p>
          </div>

          <div className="ai-visual">
            <div className="ai-chat" aria-label="Example conversation with an AI assistant">
              <div className="ai-chat-message ai-chat-user">
                Make shortas.work/app send iPhone users to the App Store and everyone else to Google Play.
              </div>
              <div className="ai-chat-tool">
                <span className="ai-chat-tool-name">shortas · update_link</span>
                <span className="ai-chat-tool-status">done</span>
              </div>
              <div className="ai-chat-message ai-chat-assistant">
                Done. iPhone visitors to <code>shortas.work/app</code> now go to the App Store, and everyone else
                goes to Google Play.
              </div>
              <div className="ai-chat-message ai-chat-user">
                Which of my links got the most clicks this month?
              </div>
              <div className="ai-chat-tool">
                <span className="ai-chat-tool-name">shortas · get_workspace_top_links</span>
                <span className="ai-chat-tool-status">done</span>
              </div>
            </div>
            <ul className="ai-clients" aria-label="Works with">
              {CLIENTS.map((c) => <li key={c} className="topic">{c}</li>)}
            </ul>
          </div>
        </div>
      </div>
    </section>
  );
};

export default AiAssistants;
