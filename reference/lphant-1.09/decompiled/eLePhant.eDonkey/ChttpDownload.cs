using System;
using System.Collections;
using System.IO;
using System.Net;
using System.Threading;
using System.Xml;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class ChttpDownload
{
	private string m_remoteUri;

	private string m_remoteInfoUri;

	private string m_fileName;

	private string m_path;

	private string m_fullpath;

	private string m_information;

	private bool m_isDownloaded;

	private Hashtable m_myInfo;

	private string m_nodeName;

	private string m_info;

	private string[] m_infoToLog;

	private Thread m_GetInfoThread;

	private Thread m_GetInfoXMLThread;

	private Thread m_DownloadFileThread;

	public string information => m_information;

	public event DownloadedEventHandler Downloaded;

	~ChttpDownload()
	{
		try
		{
			if (m_GetInfoThread != null && m_GetInfoThread.IsAlive)
			{
				m_GetInfoThread.Abort();
			}
			if (m_GetInfoXMLThread != null && m_GetInfoXMLThread.IsAlive)
			{
				m_GetInfoXMLThread.Abort();
			}
			if (m_DownloadFileThread != null && m_DownloadFileThread.IsAlive)
			{
				m_DownloadFileThread.Abort();
			}
		}
		catch
		{
		}
	}

	public bool DownloadFile(string remoteUri, string path, string fileName, bool IsThreaded)
	{
		m_remoteUri = remoteUri;
		m_path = path;
		m_fileName = fileName;
		if (IsThreaded)
		{
			m_DownloadFileThread = new Thread(m_DownloadFile);
			m_DownloadFileThread.Name = "m_DownloadFile";
			m_DownloadFileThread.Start();
		}
		else
		{
			m_DownloadFile();
		}
		return m_isDownloaded;
	}

	private void m_DownloadFile()
	{
		if (m_path.Length == 0)
		{
			m_path = CKernel.DllDirectory;
		}
		m_fullpath = Path.Combine(m_path, m_fileName);
		try
		{
			if (File.Exists(m_fullpath))
			{
				File.Copy(m_fullpath, m_fullpath + ".backup", overwrite: true);
			}
		}
		catch
		{
		}
		HttpWebRequest httpWebRequest = (HttpWebRequest)WebRequest.Create(m_remoteUri);
		httpWebRequest.UserAgent = "www.lphant.com";
		HttpWebResponse httpWebResponse = null;
		try
		{
			CLog.Log(Constants.Log.Notify, "FIL_ADDED", m_fileName);
			httpWebResponse = (HttpWebResponse)httpWebRequest.GetResponse();
		}
		catch (WebException ex)
		{
			try
			{
				if (File.Exists(m_fullpath + ".backup"))
				{
					File.Copy(m_fullpath + ".backup", m_fullpath, overwrite: true);
				}
				CLog.Log(Constants.Log.Info, ex.Message);
			}
			catch
			{
			}
			m_isDownloaded = false;
			OnDownloaded(EventArgs.Empty);
			return;
		}
		Stream responseStream = httpWebResponse.GetResponseStream();
		BinaryReader binaryReader = new BinaryReader(responseStream);
		FileStream fileStream = File.Open(m_fullpath, FileMode.Create);
		BinaryWriter binaryWriter = new BinaryWriter(fileStream);
		byte[] buffer = new byte[1024];
		for (int num = binaryReader.Read(buffer, 0, 1024); num > 0; num = binaryReader.Read(buffer, 0, 1024))
		{
			binaryWriter.Write(buffer, 0, num);
		}
		binaryWriter.Close();
		fileStream.Close();
		binaryReader.Close();
		httpWebResponse.Close();
		CLog.Log(Constants.Log.Info, "FIL_DOWNLOADED", m_fileName, m_remoteUri);
		OnDownloaded(EventArgs.Empty);
		m_isDownloaded = true;
	}

	protected virtual void OnDownloaded(EventArgs e)
	{
		if (this.Downloaded != null)
		{
			this.Downloaded(this, e);
		}
	}

	public void GetInfo(string remoteInfoUri)
	{
		m_remoteInfoUri = remoteInfoUri;
		m_GetInfoThread = new Thread(m_GetInfo);
		m_GetInfoThread.Name = "m_GetInfo";
		m_GetInfoThread.Start();
	}

	private void m_GetInfo()
	{
		try
		{
			WebClient webClient = new WebClient();
			Stream stream = webClient.OpenRead(m_remoteInfoUri);
			StreamReader streamReader = new StreamReader(stream);
			m_information = streamReader.ReadToEnd();
			CLog.Log(Constants.Log.Info, m_information);
			stream.Close();
		}
		catch (WebException ex)
		{
			CLog.Log(Constants.Log.Info, ex.Message);
		}
	}

	public void GetInfoXML(string remoteInfoUri, string[] infoToLog, bool IsThreaded)
	{
		m_remoteInfoUri = remoteInfoUri;
		m_infoToLog = infoToLog;
		if (IsThreaded)
		{
			m_GetInfoXMLThread = new Thread(m_GetInfoXML);
			m_GetInfoXMLThread.Name = "m_GetInfoXML";
			m_GetInfoXMLThread.Start();
		}
		else
		{
			m_GetInfoXML();
		}
	}

	private void m_GetInfoXML()
	{
		//IL_0008: Unknown result type (might be due to invalid IL or missing references)
		//IL_000e: Expected O, but got Unknown
		//IL_001f: Unknown result type (might be due to invalid IL or missing references)
		//IL_0024: Unknown result type (might be due to invalid IL or missing references)
		//IL_0025: Unknown result type (might be due to invalid IL or missing references)
		//IL_0027: Unknown result type (might be due to invalid IL or missing references)
		//IL_0071: Expected I4, but got Unknown
		XmlTextReader val = null;
		try
		{
			val = new XmlTextReader(m_remoteInfoUri);
			m_myInfo = new Hashtable();
			while (((XmlReader)val).Read())
			{
				XmlNodeType nodeType = ((XmlReader)val).NodeType;
				switch (nodeType - 1)
				{
				case 0:
					m_nodeName = ((XmlReader)val).Name;
					break;
				case 2:
					if (((XmlReader)val).Value.Length > 0)
					{
						m_myInfo.Add(m_nodeName, ((XmlReader)val).Value);
					}
					break;
				}
			}
		}
		catch (Exception)
		{
		}
		finally
		{
			if (val != null)
			{
				((XmlReader)val).Close();
			}
		}
		if (m_infoToLog == null)
		{
			return;
		}
		string[] infoToLog = m_infoToLog;
		foreach (string text in infoToLog)
		{
			if (text != null)
			{
				m_information = getReadInfoFromXML(text);
				if (text == "statusbar")
				{
					CLog.Log(Constants.Log.Notify, m_information);
				}
				else
				{
					CLog.Log(Constants.Log.Version, m_information);
				}
			}
		}
	}

	public string getReadInfoFromXML(string info)
	{
		m_info = info;
		try
		{
			if (m_myInfo == null || m_myInfo.Count == 0)
			{
				return "";
			}
			return m_myInfo[m_info].ToString();
		}
		catch (Exception)
		{
			return "";
		}
	}
}
